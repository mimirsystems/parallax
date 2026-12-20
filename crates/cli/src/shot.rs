//! `cargo parallax shot` and `cargo parallax record` (docs/cli-shot.md): the app crate's desktop bin runs inside a
//! private headless Weston (kiosk shell: the window fills the output), and Weston's own `weston-screenshooter` takes
//! its screenshots from outside, so an agent sees the app with no display and no person. The app needs no code for
//! it. Linux only so far; the other targets' capture tools are listed in the doc.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use resvg::tiny_skia::{IntRect, Pixmap};

use crate::cargo::{App, Profile, spawn_error, step};
use crate::config::{Config, Shot};
use crate::error::CliError;

/// Weston's socket name, inside the session's own runtime directory.
const SOCKET: &str = "parallax-shot";
/// An empty directory in the runtime directory, the clients' cursor theme path.
const NO_CURSORS: &str = "no-cursors";
const WESTON_FIX: &str = "Build Weston with Parallax's scripts/build-weston.sh and set [shot] weston to the directory it prints";
const FFMPEG_FIX: &str = "Install ffmpeg, or give --out a directory to keep the frames as PNGs";
const DEFAULT_FPS: u32 = 10;
const DEFAULT_FRAMES: u32 = 30;

/// How long each wait lasts. To tune one: change its value.
struct Timing {
    /// Weston opening its socket.
    compositor: Duration,
    /// The app's first frame (a screenshot unlike the empty output). Past it, a running app whose output still
    /// looks empty (an app whose first frames are the kiosk shell's black) is taken as drawn, with a warning.
    window: Duration,
    /// Between the screenshots `shot` compares to see the app has settled.
    settle_every: Duration,
    /// The longest `shot` waits for two equal screenshots before it takes the latest anyway.
    settle_within: Duration,
    /// Between polls of a socket or a first frame.
    poll: Duration,
}

const TIMING: Timing = Timing {
    compositor: Duration::from_secs(10),
    window: Duration::from_secs(30),
    settle_every: Duration::from_millis(250),
    settle_within: Duration::from_secs(10),
    poll: Duration::from_millis(100),
};

/// The modules the Weston build's `weston` loads by name, and where the build puts them: Weston's own
/// `WESTON_MODULE_MAP` (what its `meson devenv` sets), passed directly so Weston is our child and its pid stops it.
/// The test plugin gives the headless backend a seat: GPUI's Wayland client stops without a `wl_seat`, and
/// distributions never package the plugin, hence a build. To load another module: a row.
const MODULES: [(&str, &str); 3] = [
    (
        "headless-backend.so",
        "libweston/backend-headless/headless-backend.so",
    ),
    ("kiosk-shell.so", "kiosk-shell/kiosk-shell.so"),
    ("test-plugin.so", "tests/test-plugin.so"),
];

/// `record --out` file extension → ffmpeg's output options; any other `--out` is a directory of frames. mp4 pads to
/// even sizes, which yuv420p needs. To add a format: a row.
const VIDEOS: [(&str, &[&str]); 3] = [
    (
        "mp4",
        &[
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
        ],
    ),
    ("webm", &["-c:v", "libvpx-vp9"]),
    ("gif", &[]),
];

#[derive(Clone, Copy)]
enum Kind {
    Shot,
    Record,
}

/// What to capture.
enum Mode {
    /// One PNG, once the app has settled or after a fixed wait.
    Shot { wait: Wait },
    /// `frames` screenshots `1/fps` s apart, from the app's first frame.
    Record { frames: u32, fps: u32 },
}

enum Wait {
    /// Until two screenshots `TIMING.settle_every` apart are equal.
    Settled,
    /// `--wait <ms>` after the first frame.
    Fixed(Duration),
}

/// A rectangle in logical px, as typed (`x,y,w,h`).
struct Crop {
    text: String,
    rect: [u32; 4],
}

/// What the command line asks for.
pub enum Parsed {
    /// `--help` or `-h` among the flags: the usage text, exit 0.
    Help,
    Capture(Request),
}

pub struct Request {
    mode: Mode,
    profile: Profile,
    out: Option<PathBuf>,
    crop: Option<Crop>,
    /// `--weston <dir>`: a Weston build directory, over `[shot] weston`.
    weston: Option<PathBuf>,
    /// `--size <w>x<h>`: the output in logical px, over `[shot] size` (concurrent shots of one app at other sizes
    /// never edit its parallax.toml).
    size: Option<[u32; 2]>,
    /// `--scale <n>`: the output scale, over `[shot] scale`.
    scale: Option<u32>,
    app_args: Vec<String>,
}

/// `[parallax] shot|record <flags…> [-- <app args…>]`; `None` for any other command.
pub fn parse(args: &[String]) -> Option<Result<Parsed, CliError>> {
    let args = match args.first().map(String::as_str) {
        Some("parallax") => &args[1..],
        _ => args,
    };
    let (verb, rest) = args.split_first()?;
    let kind = match verb.as_str() {
        "shot" => Kind::Shot,
        "record" => Kind::Record,
        _ => return None,
    };
    Some(parse_flags(kind, rest))
}

fn parse_flags(kind: Kind, args: &[String]) -> Result<Parsed, CliError> {
    let (flags, app_args) = match args.iter().position(|a| a == "--") {
        Some(at) => (&args[..at], &args[at + 1..]),
        None => (args, &args[args.len()..]),
    };
    let (mut profile, mut out, mut crop, mut weston) = (Profile::Debug, None, None, None);
    let (mut size, mut scale) = (None, None);
    let (mut wait, mut frames, mut duration, mut fps) = (Wait::Settled, None, None, DEFAULT_FPS);
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let mut value = || {
            flags
                .next()
                .ok_or_else(|| CliError::Usage(format!("{flag} needs a value")))
        };
        match (kind, flag.as_str()) {
            (_, "--help" | "-h") => return Ok(Parsed::Help),
            (_, "--release") => profile = Profile::Release,
            (_, "--out") => out = Some(PathBuf::from(value()?)),
            (_, "--crop") => crop = Some(Crop::parse(value()?)?),
            (_, "--weston") => weston = Some(PathBuf::from(value()?)),
            (_, "--size") => size = Some(output_size(value()?)?),
            (_, "--scale") => scale = Some(number(flag, value()?)?),
            (Kind::Shot, "--wait") => {
                wait = Wait::Fixed(Duration::from_millis(number(flag, value()?)?.into()))
            }
            (Kind::Record, "--frames") => frames = Some(number(flag, value()?)?),
            (Kind::Record, "--duration") => duration = Some(number(flag, value()?)?),
            (Kind::Record, "--fps") => fps = number(flag, value()?)?,
            _ => return Err(CliError::Usage(format!("unknown argument {flag:?}"))),
        }
    }
    let mode = match (kind, frames, duration) {
        (Kind::Shot, _, _) => Mode::Shot { wait },
        (Kind::Record, Some(_), Some(_)) => {
            return Err(CliError::Usage(
                "give --frames or --duration, not both".into(),
            ));
        }
        (Kind::Record, Some(frames), None) => Mode::Record { frames, fps },
        (Kind::Record, None, Some(ms)) => Mode::Record {
            frames: u32::try_from((u64::from(ms) * u64::from(fps)).div_ceil(1000))
                .unwrap_or(u32::MAX),
            fps,
        },
        (Kind::Record, None, None) => Mode::Record {
            frames: DEFAULT_FRAMES,
            fps,
        },
    };
    Ok(Parsed::Capture(Request {
        mode,
        profile,
        out,
        crop,
        weston,
        size,
        scale,
        app_args: app_args.to_vec(),
    }))
}

/// A flag's value: a whole number above 0.
fn number(flag: &str, text: &str) -> Result<u32, CliError> {
    text.parse()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| {
            CliError::Usage(format!(
                "{flag} takes a whole number above 0, not {text:?} (Weston's output scale is an integer: no 1.25)"
            ))
        })
}

/// `--size`'s value: `<w>x<h>`, both whole numbers above 0.
fn output_size(text: &str) -> Result<[u32; 2], CliError> {
    let usage = || CliError::Usage(format!("--size takes <w>x<h> in px, not {text:?}"));
    let (w, h) = text.split_once('x').ok_or_else(usage)?;
    let side = |n: &str| n.trim().parse().ok().filter(|n| *n > 0).ok_or_else(usage);
    Ok([side(w)?, side(h)?])
}

impl Crop {
    fn parse(text: &str) -> Result<Crop, CliError> {
        let parts: Vec<u32> = text
            .split(',')
            .map(|part| part.trim().parse())
            .collect::<Result<_, _>>()
            .map_err(|_| CliError::Usage(format!("--crop takes x,y,w,h in px, not {text:?}")))?;
        let rect = <[u32; 4]>::try_from(parts)
            .map_err(|_| CliError::Usage(format!("--crop takes x,y,w,h in px, not {text:?}")))?;
        Ok(Crop {
            text: text.into(),
            rect,
        })
    }
}

/// Builds the app's bin, runs it in a headless Weston, captures, then stops both.
pub fn command(app_dir: &Path, config: &Config, request: Request) -> Result<(), CliError> {
    if std::env::consts::OS != "linux" {
        return Err(CliError::ShotHost(std::env::consts::OS.into()));
    }
    let app = App::find(app_dir)?;
    let bin = app.package.bin()?;
    app.build(&["--bin", &bin], request.profile, &[], &[], &[])?;
    let exe = app
        .metadata
        .target_directory
        .join(request.profile.row().dir)
        .join(&bin);
    let work = app.generated("shot");
    fs::create_dir_all(&work).map_err(io_error(&work))?;
    let weston = request
        .weston
        .as_ref()
        .or(config.shot.weston.as_ref())
        .map(|dir| app_dir.join(dir))
        .ok_or(CliError::ShotNoWeston)?;
    // The flags win over parallax.toml's [shot] size and scale.
    let shot = Shot {
        weston: None,
        size: request.size.unwrap_or(config.shot.size),
        scale: request.scale.unwrap_or(config.shot.scale),
    };
    let mut session = Session::start(weston, &shot, &app.package.name, &work)?;
    let result = session.run(&exe, &request, &shot, &work);
    session.stop();
    result
}

/// The headless Weston and the app inside it, both our children. `stop` ends them by pid and removes the runtime
/// directory; `command` calls it on every path once `start` has returned.
struct Session {
    /// The Weston build directory (scripts/build-weston.sh's), run in place.
    weston: PathBuf,
    /// Weston's own XDG_RUNTIME_DIR (mode 0700), so its socket never lands beside the desktop's.
    runtime: PathBuf,
    compositor: Child,
    app: Option<Child>,
}

impl Session {
    fn start(
        weston: PathBuf,
        shot: &Shot,
        package: &str,
        work: &Path,
    ) -> Result<Session, CliError> {
        // One directory per run, our pid in its name, so concurrent shots of one package (agents in separate
        // worktrees) never share or remove each other's socket. A run cut short by a kill leaves its directory
        // behind; any later run of the package removes those whose pid is gone (a directory with our own pid is
        // one of those: its owner is dead).
        let prefix = format!("parallax-shot-{package}-");
        let temp = std::env::temp_dir();
        for entry in fs::read_dir(&temp).into_iter().flatten().flatten() {
            let pid = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix(&prefix))
                .and_then(|pid| pid.parse::<u32>().ok());
            let alive = |pid: u32| {
                pid != std::process::id() && Path::new("/proc").join(pid.to_string()).exists()
            };
            if pid.is_some_and(|pid| !alive(pid)) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        let runtime = temp.join(format!("{prefix}{}", std::process::id()));
        // Only Unix sets a mode on the builder.
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut dir = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
        dir.create(&runtime).map_err(io_error(&runtime))?;
        let no_cursors = runtime.join(NO_CURSORS);
        fs::create_dir(&no_cursors).map_err(io_error(&no_cursors))?;
        let log = work.join("weston.log");
        let mut cmd = Command::new(weston.join("frontend/weston"));
        let modules: String = MODULES
            .iter()
            .map(|(name, path)| format!("{name}={};", weston.join(path).display()))
            .collect();
        // --debug lets weston-screenshooter capture; no DISPLAY or WAYLAND_DISPLAY, so Weston never opens on the
        // desktop's display.
        cmd.args([
            "--backend=headless",
            "--renderer=pixman",
            "--shell=kiosk",
            "--debug",
            "--modules=test-plugin.so",
        ])
        .arg(format!("--socket={SOCKET}"))
        .arg(format!("--width={}", shot.size[0]))
        .arg(format!("--height={}", shot.size[1]))
        .arg(format!("--scale={}", shot.scale))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("XDG_RUNTIME_DIR", &runtime)
        .env("WESTON_MODULE_MAP", modules)
        .stdin(Stdio::null());
        die_with_us(&mut cmd);
        let spawned = log_to(&mut cmd, &log).and_then(|()| {
            cmd.spawn()
                .map_err(|source| spawn_error(&cmd, WESTON_FIX, source))
        });
        match spawned {
            Ok(compositor) => Ok(Session {
                weston,
                runtime,
                compositor,
                app: None,
            }),
            Err(error) => {
                let _ = fs::remove_dir_all(&runtime);
                Err(error)
            }
        }
    }

    /// Waits for Weston, launches the app, waits for its first frame, then captures what `request` asks for.
    fn run(
        &mut self,
        exe: &Path,
        request: &Request,
        shot: &Shot,
        work: &Path,
    ) -> Result<(), CliError> {
        let weston_log = work.join("weston.log");
        let socket = self.runtime.join(SOCKET);
        let started = Instant::now();
        while !socket.exists() {
            let exited = matches!(self.compositor.try_wait(), Ok(Some(_)));
            if exited || started.elapsed() > TIMING.compositor {
                return Err(CliError::ShotNoCompositor(weston_log));
            }
            std::thread::sleep(TIMING.poll);
        }

        // The output before the app: what "no window yet" looks like.
        let empty = self.screenshot()?;
        let app_log = work.join("app.log");
        let mut cmd = Command::new(exe);
        cmd.args(&request.app_args).stdin(Stdio::null());
        self.client(&mut cmd);
        die_with_us(&mut cmd);
        log_to(&mut cmd, &app_log)?;
        self.app = Some(
            cmd.spawn()
                .map_err(|source| spawn_error(&cmd, "Build the app with cargo build", source))?,
        );

        let first = self.first_frame(empty, &app_log)?;
        match request.mode {
            Mode::Shot { ref wait } => {
                let shot_png = match wait {
                    Wait::Settled => self.settled(first)?,
                    Wait::Fixed(after) => {
                        std::thread::sleep(*after);
                        self.screenshot()?
                    }
                };
                let out = request.out.clone().unwrap_or_else(|| work.join("shot.png"));
                save(shot_png, request.crop.as_ref(), shot.scale, &out)?;
                println!("cargo parallax: shot {}", out.display());
                Ok(())
            }
            Mode::Record { frames, fps } => self.record(frames, fps, request, shot.scale, work),
        }
    }

    /// Points a client at this session's Weston. Without DISPLAY it can never fall back to the desktop's X server.
    /// XCURSOR_PATH (libXcursor's, which GPUI's wayland-cursor reads) names an empty directory: no cursor theme, so
    /// the app sets no cursor image and none shows in the screenshots.
    fn client(&self, cmd: &mut Command) {
        cmd.env_remove("DISPLAY")
            .env_remove("WAYLAND_SOCKET")
            .env_remove("XCURSOR_THEME")
            .env("XCURSOR_PATH", self.runtime.join(NO_CURSORS))
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env("WAYLAND_DISPLAY", SOCKET);
    }

    /// One screenshot of the whole output, in physical px.
    fn screenshot(&self) -> Result<Pixmap, CliError> {
        let dir = self.runtime.join("shots");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).map_err(io_error(&dir))?;
        let mut cmd = Command::new(self.weston.join("clients/weston-screenshooter"));
        self.client(&mut cmd);
        cmd.env("XDG_PICTURES_DIR", &dir).stdout(Stdio::null());
        step(&mut cmd, "weston-screenshooter", WESTON_FIX, String::new())?;
        let png = fs::read_dir(&dir)
            .map_err(io_error(&dir))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|e| e == "png"))
            .ok_or_else(|| CliError::ShotNoPng(dir.clone()))?;
        let bytes = fs::read(&png).map_err(io_error(&png))?;
        Pixmap::decode_png(&bytes).map_err(|e| CliError::ShotPng(format!("{}: {e}", png.display())))
    }

    /// The first screenshot unlike `empty` (the output before the app), so a first frame of one flat colour counts.
    /// One that matches it all through `TIMING.window` while the app runs is taken anyway, with a warning: the app
    /// may draw exactly the empty output's black. An app that exits first drew no window.
    fn first_frame(&mut self, empty: Pixmap, app_log: &Path) -> Result<Pixmap, CliError> {
        let started = Instant::now();
        loop {
            let shot = self.screenshot()?;
            if shot.data() != empty.data() {
                return Ok(shot);
            }
            let exited = match self.app.as_mut().map(Child::try_wait) {
                Some(Ok(Some(_))) => true,
                Some(Ok(None)) | Some(Err(_)) | None => false,
            };
            match (exited, started.elapsed() > TIMING.window) {
                (true, _) => {
                    return Err(CliError::ShotNoWindow {
                        log: app_log.to_path_buf(),
                    });
                }
                (false, true) => {
                    eprintln!(
                        "cargo parallax: the output still looks empty after {} s; taking it as the app's first frame (its log: {})",
                        TIMING.window.as_secs(),
                        app_log.display()
                    );
                    return Ok(shot);
                }
                (false, false) => std::thread::sleep(TIMING.poll),
            }
        }
    }

    /// Screenshots `TIMING.settle_every` apart until two are equal (or `TIMING.settle_within` passes).
    fn settled(&self, mut last: Pixmap) -> Result<Pixmap, CliError> {
        let started = Instant::now();
        loop {
            std::thread::sleep(TIMING.settle_every);
            let next = self.screenshot()?;
            if next.data() == last.data() {
                return Ok(next);
            }
            if started.elapsed() > TIMING.settle_within {
                eprintln!(
                    "cargo parallax: the app was still changing after {} s; taking the latest frame (use --wait <ms> for a fixed wait)",
                    TIMING.settle_within.as_secs()
                );
                return Ok(next);
            }
            last = next;
        }
    }

    /// `frames` screenshots on a `1/fps` s grid from now, as `frame-NNNN.png`, then a video when `--out` names one.
    fn record(
        &self,
        frames: u32,
        fps: u32,
        request: &Request,
        scale: u32,
        work: &Path,
    ) -> Result<(), CliError> {
        let video = request.out.as_ref().and_then(|out| {
            let ext = out.extension()?.to_str()?;
            VIDEOS
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(ext))
                .map(|(_, options)| (out, *options))
        });
        let dir = match (&video, &request.out) {
            (None, Some(out)) => out.clone(),
            (Some(_), _) | (None, None) => work.join("frames"),
        };
        fs::create_dir_all(&dir).map_err(io_error(&dir))?;
        let interval = Duration::from_secs_f64(1.0 / f64::from(fps));
        let started = Instant::now();
        for index in 0..frames {
            let due = started + interval * index;
            if let Some(ahead) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(ahead);
            }
            let frame = self.screenshot()?;
            save(
                frame,
                request.crop.as_ref(),
                scale,
                &dir.join(format!("frame-{index:04}.png")),
            )?;
        }
        let took = started.elapsed().as_secs_f64();
        println!(
            "cargo parallax: {frames} frames in {took:.2} s ({:.1} fps; asked {fps}) in {}",
            f64::from(frames) / took,
            dir.display()
        );
        let Some((out, options)) = video else {
            return Ok(());
        };
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-loglevel", "error", "-framerate"])
            .arg(fps.to_string())
            .arg("-i")
            .arg(dir.join("frame-%04d.png"))
            .arg("-frames:v")
            .arg(frames.to_string())
            .args(options)
            .arg(out);
        step(&mut cmd, "ffmpeg", FFMPEG_FIX, String::new())?;
        println!("cargo parallax: video {}", out.display());
        Ok(())
    }

    /// Ends the app, then Weston (by pid), and removes the runtime directory.
    fn stop(mut self) {
        for child in self.app.iter_mut().chain([&mut self.compositor]) {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.runtime);
    }
}

/// Has the kernel SIGKILL the child when `cargo parallax` dies for any reason (Ctrl-C, kill, a panic), so Weston and
/// the app never outlive it. Linux's `PR_SET_PDEATHSIG`; `shot` runs on Linux only.
fn die_with_us(cmd: &mut Command) {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = std::process::id();
        // SAFETY: the closure runs in the forked child before exec and calls only prctl, getppid and _exit, which
        // are async-signal-safe; it allocates nothing and touches no lock.
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // We died between fork and prctl: the signal will never come, so go now.
                if u32::try_from(libc::getppid()) != Ok(parent) {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = cmd;
}

/// Sends a child's stdout and stderr to `log`.
fn log_to(cmd: &mut Command, log: &Path) -> Result<(), CliError> {
    let file = File::create(log).map_err(io_error(log))?;
    let copy = file.try_clone().map_err(io_error(log))?;
    cmd.stdout(copy).stderr(file);
    Ok(())
}

/// Writes `pixmap` to `out` as PNG, cut to `crop` (logical px, times the output's `scale`) when given.
fn save(pixmap: Pixmap, crop: Option<&Crop>, scale: u32, out: &Path) -> Result<(), CliError> {
    let pixmap = match crop {
        None => pixmap,
        Some(crop) => {
            let [x, y, w, h] = crop.rect.map(|v| v.saturating_mul(scale));
            // clone_rect trims a rectangle partly outside the image; a crop must lie wholly inside.
            let inside = x
                .checked_add(w)
                .is_some_and(|right| right <= pixmap.width())
                && y.checked_add(h)
                    .is_some_and(|bottom| bottom <= pixmap.height());
            i32::try_from(x)
                .ok()
                .filter(|_| inside)
                .zip(i32::try_from(y).ok())
                .and_then(|(x, y)| IntRect::from_xywh(x, y, w, h))
                .and_then(|rect| pixmap.clone_rect(rect))
                .ok_or_else(|| CliError::ShotCrop {
                    crop: crop.text.clone(),
                    width: pixmap.width(),
                    height: pixmap.height(),
                })?
        }
    };
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(io_error(parent))?;
    }
    pixmap
        .save_png(out)
        .map_err(|e| CliError::ShotPng(format!("{}: {e}", out.display())))
}

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> CliError + '_ {
    move |source| CliError::Io {
        path: path.to_path_buf(),
        source,
    }
}
