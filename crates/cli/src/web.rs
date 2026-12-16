//! `cargo parallax run web` and `build web`: the app's cdylib built for wasm32, wasm-bindgen's loader, a host page
//! from templates/web/, and (for `run`) a small HTTP server. Step by step in docs/cli-web.md. Decisions are pure
//! functions over plain values; `command`, `build_dist` and `serve` are the thin shell.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};

use crate::Verb;
use crate::cargo::{App, Metadata, Profile, step};
use crate::config::{Config, Icon, Rgb, Web};
use crate::doctor;
use crate::error::CliError;
use crate::icon::{ICON_KEY, Layers};
use crate::splash::Splash;
use crate::template::{self, render, write, xml_escape};

const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// Where `run web` listens without `--host` / `--port`: this machine only.
const DEFAULT_ADDR: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);

/// Pages written from templates/web/ (`{{key}}` filled from `site_vars`). `index.html` is the app's own
/// `web.index` instead when set. To add a file: put it under templates/web/ and add a row.
const TEMPLATES: [(&str, &str); 2] = [
    ("index.html", include_str!("../templates/web/index.html")),
    (
        "manifest.json",
        include_str!("../templates/web/manifest.json"),
    ),
];

/// `app.icon = "icon.svg"`, copied as is: browsers draw SVG favicons and manifest icons.
const ICON: &str = "favicon.svg";

/// `[app.splash]`'s SVG, copied as is and drawn by the page's CSS until GPUI's first frame.
const SPLASH: &str = "splash.svg";

/// One icon file of the site, linked by the page and listed by the manifest.
struct IconFile {
    name: String,
    /// The `sizes` attribute: `any` for SVG, `<px>x<px>` for PNG.
    sizes: String,
    mime: &'static str,
    bytes: Vec<u8>,
}

/// `app.icon = "icon.svg"` as the site's icon.
fn svg_icon(bytes: Vec<u8>) -> IconFile {
    IconFile {
        name: ICON.into(),
        sizes: "any".into(),
        mime: "image/svg+xml",
        bytes,
    }
}

/// `[app.splash]` on the page: the SVG as is, its size in CSS px, the colours.
struct WebSplash {
    svg: Vec<u8>,
    size: (f32, f32),
    color: Rgb,
    tint: Option<Rgb>,
}

/// wasm-bindgen's output directory, next to index.html.
const PKG: &str = "pkg";

/// The WebAssembly features rustc's wasm32-unknown-unknown target turns on by default, which wasm-opt must accept.
/// To follow a new rustc default: add its wasm-opt flag.
const WASM_OPT_FEATURES: [&str; 6] = [
    "--enable-bulk-memory",
    "--enable-multivalue",
    "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int",
    "--enable-reference-types",
    "--enable-sign-ext",
];

/// Host OS → the command that opens a URL in the default browser, the URL its last argument. Each takes the URL as
/// one argument, never through a shell (Windows' `cmd /C start` would run what follows a `&`). To add a host: add a row.
const OPENERS: [(&str, &str, &[&str]); 3] = [
    ("linux", "xdg-open", &[]),
    ("macos", "open", &[]),
    ("windows", "rundll32", &["url.dll,FileProtocolHandler"]),
];

/// File extension → `Content-Type`. Browsers compile `.wasm` streaming only as `application/wasm`. To serve a new
/// kind: add a row.
const MIME_TYPES: [(&str, &str); 21] = [
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("wasm", "application/wasm"),
    ("json", "application/json"),
    ("webmanifest", "application/manifest+json"),
    ("css", "text/css; charset=utf-8"),
    ("txt", "text/plain; charset=utf-8"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("avif", "image/avif"),
    ("ico", "image/x-icon"),
    ("ttf", "font/ttf"),
    ("otf", "font/otf"),
    ("woff2", "font/woff2"),
    ("mp4", "video/mp4"),
    ("m4s", "video/iso.segment"),
    ("m3u8", "application/vnd.apple.mpegurl"),
];
const DEFAULT_MIME: &str = "application/octet-stream";

/// The most a request line and its headers may take: a browser's GET head is well under 2 KiB.
const HEAD_LIMIT: u64 = 16 * 1024;
/// How long one read of a request may wait, so a client that never finishes its head does not hold a thread.
const READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

struct WebArgs {
    profile: Profile,
    addr: SocketAddr,
    open: bool,
}

/// `build web [--release]` writes the site; `run web [--release] [--port <n>] [--host <address>] [--open] [-- <app
/// args>]` also serves it. A page has no argv, so the app's arguments become the URL's query (`-- offset view=x` →
/// `?offset&view=x`, each part percent-encoded), which the app reads from `location`.
pub fn command(
    verb: Verb,
    app_dir: &Path,
    config: &Config,
    flags: &[String],
    app: &[String],
) -> Result<(), CliError> {
    let args = parse_args(verb, flags)?;
    match verb {
        Verb::Build => build_dist(app_dir, config, args.profile).map(|_| ()),
        Verb::Run => {
            // Bound before the long build, so a port in use fails in a second.
            let addr = args.addr;
            let listener =
                TcpListener::bind(addr).map_err(|source| CliError::Bind { addr, source })?;
            let dist = build_dist(app_dir, config, args.profile)?;
            serve(listener, &dist, &page_url(addr, app), args.open)
        }
    }
}

/// Flags after `run web`, or `build web`, which takes only `--release`.
fn parse_args(verb: Verb, args: &[String]) -> Result<WebArgs, CliError> {
    let mut out = WebArgs {
        profile: Profile::Debug,
        addr: DEFAULT_ADDR,
        open: false,
    };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut value = |what: &str| {
            rest.next()
                .ok_or_else(|| CliError::Usage(format!("{arg} needs {what}")))
        };
        match (arg.as_str(), verb) {
            ("--release", _) => out.profile = Profile::Release,
            ("--port", Verb::Run) => {
                let port = value("a port number")?;
                out.addr.set_port(port.parse().map_err(|_| {
                    CliError::Usage(format!("--port {port:?} is not a port number"))
                })?);
            }
            ("--host", Verb::Run) => {
                let host = value("an IP address")?;
                out.addr.set_ip(host.parse().map_err(|_| {
                    CliError::Usage(format!(
                        "--host {host:?} is not an IP address (0.0.0.0 serves the LAN)"
                    ))
                })?);
            }
            ("--open", Verb::Run) => out.open = true,
            (other, _) => return Err(CliError::Usage(format!("unknown argument {other:?}"))),
        }
    }
    Ok(out)
}

/// Builds the app and writes the deployable site to `<target dir>/parallax/web/<package>/`; returns that directory.
fn build_dist(app_dir: &Path, config: &Config, profile: Profile) -> Result<PathBuf, CliError> {
    let app = App::find(app_dir)?;
    let lib = app.package.cdylib()?;
    // Fail on a missing or mismatched wasm-bindgen before the long build (doctor.rs's table).
    let want = bindgen_version(&app.metadata, &app.package.name)?;
    doctor::require(
        "web",
        std::env::consts::OS,
        &doctor::Needs {
            triples: vec!["wasm32-unknown-unknown".into()],
            bindgen: Some(want),
        },
    )?;

    let read = |rel: &Path| template::read(&app_dir.join(rel));
    let index = match &config.web.index {
        Some(path) => Some(String::from_utf8_lossy(&read(path)?).into_owned()),
        None => None,
    };
    let icons = match &config.icon {
        None => Vec::new(),
        Some(Icon::Svg(path)) => {
            let bytes = std::fs::read(app_dir.join(path)).map_err(|source| CliError::IconRead {
                key: ICON_KEY,
                path: app_dir.join(path),
                source,
            })?;
            vec![svg_icon(bytes)]
        }
        // MAUI's generic icon sizes, each the whole icon as a PNG (icon.rs).
        Some(Icon::Layers(layers)) => Layers::read(app_dir, layers)?
            .web_icons()?
            .into_iter()
            .map(|(px, bytes)| IconFile {
                name: format!("favicon-{px}x{px}.png"),
                sizes: format!("{px}x{px}"),
                mime: "image/png",
                bytes,
            })
            .collect(),
    };
    let splash = match &config.splash {
        None => None,
        Some(splash) => Some(WebSplash {
            // Parsed first, so a missing or bad SVG names app.splash.file.
            size: Splash::read(app_dir, splash)?.size(),
            svg: read(&splash.file)?,
            color: splash.color,
            tint: splash.tint,
        }),
    };
    let assets = config
        .web
        .assets
        .iter()
        .map(|path| {
            let name = path
                .file_name()
                .ok_or_else(|| CliError::AssetName(path.clone()))?;
            Ok((name.to_string_lossy().into_owned(), read(path)?))
        })
        .collect::<Result<Vec<_>, CliError>>()?;
    let files = site_files(&config.web, &lib, index, icons, splash, assets)?;

    let link_args: Vec<String> = profile
        .row()
        .wasm_link_args
        .iter()
        .map(|arg| arg.to_string())
        .collect();
    app.build(&["--lib"], profile, &[WASM_TARGET], &[], &link_args)?;

    let dist = app.generated("web");
    template::clear(&dist)?;
    let wasm = app.artifact(WASM_TARGET, profile, &format!("{lib}.wasm"));
    let pkg = dist.join(PKG);
    step(
        Command::new("wasm-bindgen")
            .args(["--target", "web", "--no-typescript", "--out-name", &lib])
            .args(profile.row().wasm_bindgen)
            .arg("--out-dir")
            .arg(&pkg)
            .arg(&wasm),
        "wasm-bindgen",
        BINDGEN_FIX,
        String::new(),
    )?;
    if profile.row().wasm_opt {
        optimise(&pkg.join(format!("{lib}_bg.wasm")))?;
    }
    for (path, bytes) in &files {
        write(&dist.join(path), bytes)?;
    }
    template::copy_assets(app_dir, config, &dist.join("assets"))?;
    println!("cargo parallax: web app in {}", dist.display());
    Ok(dist)
}

const BINDGEN_FIX: &str = "Install wasm-bindgen-cli (see the version check above)";

/// wasm-opt `-O` in place, when binaryen's wasm-opt is on PATH; without it the release build stays unoptimised.
fn optimise(wasm: &Path) -> Result<(), CliError> {
    let out = wasm.with_extension("opt.wasm");
    let mut cmd = Command::new("wasm-opt");
    cmd.arg("-O")
        .args(WASM_OPT_FEATURES)
        .arg(wasm)
        .arg("-o")
        .arg(&out);
    match cmd.status() {
        Ok(status) if status.success() => {
            std::fs::rename(&out, wasm).map_err(|source| CliError::Io {
                path: wasm.to_path_buf(),
                source,
            })
        }
        Ok(status) => Err(CliError::StepFailed {
            step: "wasm-opt",
            status,
            hint: String::new(),
        }),
        Err(_) => {
            println!(
                "cargo parallax: wasm-opt not found, so the .wasm is not size-optimised. Install binaryen to optimise"
            );
            Ok(())
        }
    }
}

/// The wasm-bindgen crate version in the app's lock file. wasm-bindgen-cli must be exactly this version.
fn bindgen_version(metadata: &Metadata, package: &str) -> Result<String, CliError> {
    let mut versions: Vec<&str> = metadata
        .packages
        .iter()
        .filter(|p| p.name == "wasm-bindgen")
        .map(|p| p.version.as_str())
        .collect();
    versions.sort_unstable();
    versions.dedup();
    match versions[..] {
        [] => Err(CliError::NoWasmBindgen(package.to_string())),
        [one] => Ok(one.to_string()),
        _ => Err(CliError::SeveralWasmBindgens(
            versions.iter().map(|v| v.to_string()).collect(),
        )),
    }
}

/// The wasm-bindgen version the app in `app_dir` locks, when it is an app that has one (for `doctor`).
pub fn locked_bindgen_version(app_dir: &Path) -> Option<String> {
    let app = App::find(app_dir).ok()?;
    bindgen_version(&app.metadata, &app.package.name).ok()
}

/// `0.2.130` from `wasm-bindgen --version`'s `wasm-bindgen 0.2.130`.
pub fn cli_version(stdout: &str) -> Option<String> {
    stdout
        .trim()
        .strip_prefix("wasm-bindgen ")
        .map(|v| v.split_whitespace().next().unwrap_or(v).to_string())
}

/// Every file of the site but `pkg/`: (path in the site, bytes). Pure: the shell reads the inputs.
fn site_files(
    web: &Web,
    lib: &str,
    index: Option<String>,
    icons: Vec<IconFile>,
    splash: Option<WebSplash>,
    assets: Vec<(String, Vec<u8>)>,
) -> Result<Vec<(String, Vec<u8>)>, CliError> {
    let vars = site_vars(web, lib, &icons, splash.as_ref());
    let mut files: Vec<(String, Vec<u8>)> = TEMPLATES
        .iter()
        .map(|(path, template)| {
            let text = match (*path, &index) {
                ("index.html", Some(own)) => own.as_str(),
                _ => template,
            };
            (path.to_string(), render(text, &vars).into_bytes())
        })
        .collect();
    files.extend(icons.into_iter().map(|icon| (icon.name, icon.bytes)));
    files.extend(splash.map(|splash| (SPLASH.into(), splash.svg)));
    for (name, bytes) in assets {
        if name == PKG || files.iter().any(|(path, _)| *path == name) {
            return Err(CliError::AssetClash(name));
        }
        files.push((name, bytes));
    }
    Ok(files)
}

/// `{{key}}` values for the templates (and the app's own `web.index`), escaped for where each lands.
fn site_vars(
    web: &Web,
    lib: &str,
    icons: &[IconFile],
    splash: Option<&WebSplash>,
) -> Vec<(&'static str, String)> {
    let icon_links = icons
        .iter()
        .map(|icon| {
            format!(
                r#"  <link rel="icon" type="{}" sizes="{}" href="{}">"#,
                icon.mime, icon.sizes, icon.name
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let icons_json = serde_json::Value::Array(
        icons
            .iter()
            .map(|icon| serde_json::json!({ "src": icon.name, "sizes": icon.sizes, "type": icon.mime }))
            .collect(),
    )
    .to_string();
    let hex = |[r, g, b]: Rgb| format!("#{r:02x}{g:02x}{b:02x}");
    // The splash paints under the body's children (z-index -1), so gpui_web's canvas covers it from its first frame;
    // a tint draws the colour through the SVG as a mask (MAUI's SrcIn tint).
    let splash_css = match splash {
        None => String::new(),
        Some(splash) => {
            let (w, h) = splash.size;
            let image = format!("url({SPLASH}) center / {w}px {h}px no-repeat");
            let paint = match splash.tint {
                None => format!("background: {image};"),
                Some(tint) => format!(
                    "background: {}; -webkit-mask: {image}; mask: {image};",
                    hex(tint)
                ),
            };
            format!(
                " html {{ background: {}; }} body {{ background: transparent; }} body::before {{ content: \"\"; position: fixed; inset: 0; z-index: -1; {paint} }}",
                hex(splash.color)
            )
        }
    };
    vec![
        ("title", xml_escape(&web.title)),
        (
            "title_json",
            serde_json::Value::from(web.title.as_str()).to_string(),
        ),
        // Checked to be #rgb or #rrggbb (config.rs), so it needs no escaping.
        ("background", web.background.clone()),
        ("lib", lib.to_string()),
        ("icon_links", icon_links),
        ("icons_json", icons_json),
        ("splash_css", splash_css),
    ]
}

/// Serves `dist` on `listener` until the process is stopped, at most 32 threads at a time:
/// a client that connects and stalls holds its slot until the read timeout, never more.
fn serve(listener: TcpListener, dist: &Path, url: &str, open: bool) -> Result<(), CliError> {
    println!(
        "cargo parallax: serving {} at {url} (Ctrl-C stops)",
        dist.display()
    );
    if open {
        open_browser(url);
    }
    const MAX_CONNECTIONS: usize = 32;
    let active = Arc::new((Mutex::new(0usize), Condvar::new()));
    for stream in listener.incoming().flatten() {
        let (lock, free) = &*active;
        {
            let mut count = lock
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while *count >= MAX_CONNECTIONS {
                count = free
                    .wait(count)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            *count += 1;
        }
        let dist = dist.to_path_buf();
        let active = active.clone();
        std::thread::spawn(move || {
            respond(stream, &dist);
            let (lock, free) = &*active;
            if let Ok(mut count) = lock.lock() {
                *count = count.saturating_sub(1);
                free.notify_one();
            }
        });
    }
    Ok(())
}

/// The URL to print and open: an unspecified address (0.0.0.0, ::) is reached through loopback on this machine.
fn page_url(addr: SocketAddr, app: &[String]) -> String {
    let ip = match addr.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    // `name=value` keeps its first `=`; everything else that is not URL-safe is percent-encoded.
    let param = |arg: &String| match arg.split_once('=') {
        Some((name, value)) => format!("{}={}", percent_encode(name), percent_encode(value)),
        None => percent_encode(arg),
    };
    let query = match app {
        [] => String::new(),
        app => format!("?{}", app.iter().map(param).collect::<Vec<_>>().join("&")),
    };
    format!("http://{}/{query}", SocketAddr::new(ip, addr.port()))
}

/// `text` with every byte but RFC 3986's unreserved ones (letters, digits, `-._~`) as `%XX`.
fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(
            |b| match b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                true => char::from(b).to_string(),
                false => format!("%{b:02X}"),
            },
        )
        .collect()
}

/// Opens `url` in the default browser; a failure only prints, the server keeps running.
fn open_browser(url: &str) {
    let opened = match OPENERS
        .iter()
        .find(|(os, _, _)| *os == std::env::consts::OS)
    {
        Some((_, program, args)) => Command::new(program)
            .args(*args)
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("{program}: {e}")),
        None => Err(format!("no opener for {}", std::env::consts::OS)),
    };
    if let Err(why) = opened {
        println!("cargo parallax: cannot open a browser ({why}); open {url} yourself");
    }
}

/// What a request gets.
#[derive(Debug, PartialEq)]
enum Reply {
    /// A file under the site; `body: false` for HEAD.
    File {
        path: String,
        body: bool,
    },
    Error(Status),
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum Status {
    Ok,
    PartialContent,
    NotModified,
    BadRequest,
    NotFound,
    MethodNotAllowed,
}

impl Status {
    fn line(self) -> &'static str {
        match self {
            Status::Ok => "200 OK",
            Status::PartialContent => "206 Partial Content",
            Status::NotModified => "304 Not Modified",
            Status::BadRequest => "400 Bad Request",
            Status::NotFound => "404 Not Found",
            Status::MethodNotAllowed => "405 Method Not Allowed",
        }
    }
}

/// An HTTP request line → the file it asks for. `/` and `…/` are `index.html`. The path is percent-decoded, then
/// every segment must be one plain file name (`Component::Normal`, no `:` or `\`), so `..`, `.`, empty segments,
/// Windows drive prefixes (`/C:/…`) and encoded escapes (`/%2e%2e/…`) are refused and nothing outside the site is
/// reachable. The query and fragment are ignored.
fn route(request_line: &str) -> Reply {
    let [method, target, _version] = request_line.split_whitespace().collect::<Vec<_>>()[..] else {
        return Reply::Error(Status::BadRequest);
    };
    let body = match method {
        "GET" => true,
        "HEAD" => false,
        _ => return Reply::Error(Status::MethodNotAllowed),
    };
    let path = target.split(['?', '#']).next().unwrap_or("");
    let Some(path) = path.strip_prefix('/').and_then(percent_decode) else {
        return Reply::Error(Status::BadRequest);
    };
    let path = match path.is_empty() || path.ends_with('/') {
        true => format!("{path}index.html"),
        false => path,
    };
    let file_name = |segment: &str| {
        !segment.contains([':', '\\', '\0'])
            && matches!(
                Path::new(segment).components().collect::<Vec<_>>()[..],
                [Component::Normal(_)]
            )
    };
    match path.split('/').all(file_name) {
        true => Reply::File { path, body },
        false => Reply::Error(Status::NotFound),
    }
}

/// A `Range` header's one byte range over `len` bytes (RFC 9110 section 14.1.2: `bytes=a-b`, `a-`, `-n`); `None` for
/// any other value, which gets the whole file. Media elements and AVPlayer ask for ranges, and Safari plays no video
/// from a server that ignores them.
fn byte_range(value: &str, len: usize) -> Option<std::ops::Range<usize>> {
    let (start, end) = value.strip_prefix("bytes=")?.split_once('-')?;
    let (start, end) = match (start.parse::<usize>(), end.parse::<usize>()) {
        (Ok(start), Ok(end)) => (start, end.min(len.checked_sub(1)?)),
        (Ok(start), Err(_)) if end.is_empty() => (start, len.checked_sub(1)?),
        (Err(_), Ok(suffix)) if start.is_empty() => {
            (len.checked_sub(suffix.min(len))?, len.checked_sub(1)?)
        }
        _ => return None,
    };
    (start <= end).then_some(start..end + 1)
}

/// `%XX` escapes → bytes, read as UTF-8; `None` for a bad escape or bytes that are not UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'%' => {
                let hex = [rest.next()?, rest.next()?];
                u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?
            }
            byte => byte,
        });
    }
    String::from_utf8(bytes).ok()
}

fn mime_type(path: &str) -> &'static str {
    let extension = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    MIME_TYPES
        .iter()
        .find(|(e, _)| e.eq_ignore_ascii_case(extension))
        .map(|(_, mime)| *mime)
        .unwrap_or(DEFAULT_MIME)
}

/// A file's validator: its size and modification time, so a rebuild changes it and nothing reads the file for it.
fn etag(meta: &std::fs::Metadata) -> String {
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .unwrap_or_default();
    format!("W/\"{:x}-{:x}\"", meta.len(), modified.as_nanos())
}

/// Whether an `If-None-Match` value (`*` or a list of tags, compared weakly: RFC 9110 section 13.1.2) names `etag`.
fn not_modified(if_none_match: &str, etag: &str) -> bool {
    let opaque = |tag: &str| tag.trim().trim_start_matches("W/").to_string();
    if_none_match.trim() == "*"
        || if_none_match
            .split(',')
            .any(|tag| opaque(tag) == opaque(etag))
}

/// Answers one connection: reads the request head (at most `HEAD_LIMIT` bytes, each read within `READ_TIMEOUT`),
/// writes one response, closes. A client that hangs up early, stalls or sends a huge head only loses its own response.
/// Files carry an `ETag` and `Cache-Control: no-cache`: the browser asks on every load, so a rebuild shows on reload,
/// and an unchanged file is a `304` answered from its cache, where Chromium also keeps the compiled `.wasm`.
fn respond(stream: TcpStream, dist: &Path) {
    if stream.set_read_timeout(Some(READ_TIMEOUT)).is_err() {
        return;
    }
    let mut reader = BufReader::new((&stream).take(HEAD_LIMIT));
    let mut request_line = String::new();
    if !matches!(reader.read_line(&mut request_line), Ok(n) if n > 0) {
        return;
    }
    // The headers: read to the blank line so the client sees its request taken; only `If-None-Match` and `Range`
    // are kept.
    let mut header = String::new();
    let mut if_none_match = None;
    let mut range = None;
    while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
        if let Some((name, value)) = header.split_once(':') {
            let value = Some(value.trim().to_string());
            match name.trim().to_ascii_lowercase().as_str() {
                "if-none-match" => if_none_match = value,
                "range" => range = value,
                _ => {}
            }
        }
        header.clear();
    }
    // `headers`: the response's own header lines (ETag, Content-Range), each ending in CRLF.
    let (status, mime, headers, bytes, body) = match route(&request_line) {
        Reply::File { path, body } => {
            let file = dist.join(&path);
            let mime = mime_type(&path);
            match std::fs::metadata(&file) {
                Ok(meta) => {
                    let tag = etag(&meta);
                    if if_none_match
                        .as_deref()
                        .is_some_and(|v| not_modified(v, &tag))
                    {
                        let headers = format!("ETag: {tag}\r\n");
                        (Status::NotModified, mime, headers, Vec::new(), false)
                    } else {
                        let len = meta.len() as usize;
                        match range.as_deref().and_then(|v| byte_range(v, len)) {
                            // Only the asked-for part is read, not the whole file.
                            Some(part) => {
                                let headers = format!(
                                    "ETag: {tag}\r\nContent-Range: bytes {}-{}/{len}\r\n",
                                    part.start,
                                    part.end - 1
                                );
                                let bytes = (|| {
                                    use std::io::{Read, Seek, SeekFrom};
                                    let mut file = std::fs::File::open(&file)?;
                                    file.seek(SeekFrom::Start(part.start as u64))?;
                                    let mut bytes = vec![0; part.end - part.start];
                                    file.read_exact(&mut bytes)?;
                                    Ok::<_, std::io::Error>(bytes)
                                })();
                                match bytes {
                                    Ok(bytes) => {
                                        (Status::PartialContent, mime, headers, bytes, body)
                                    }
                                    Err(_) => (
                                        Status::NotFound,
                                        DEFAULT_MIME,
                                        String::new(),
                                        Vec::new(),
                                        body,
                                    ),
                                }
                            }
                            None => match std::fs::read(&file) {
                                Ok(bytes) => {
                                    (Status::Ok, mime, format!("ETag: {tag}\r\n"), bytes, body)
                                }
                                Err(_) => (
                                    Status::NotFound,
                                    DEFAULT_MIME,
                                    String::new(),
                                    Vec::new(),
                                    body,
                                ),
                            },
                        }
                    }
                }
                Err(_) => (
                    Status::NotFound,
                    DEFAULT_MIME,
                    String::new(),
                    Vec::new(),
                    body,
                ),
            }
        }
        Reply::Error(status) => (status, DEFAULT_MIME, String::new(), Vec::new(), true),
    };
    println!("{} → {}", request_line.trim_end(), status.line());
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\n{headers}Accept-Ranges: bytes\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
        status.line(),
        bytes.len()
    );
    let mut stream = &stream;
    let _ = stream.write_all(head.as_bytes());
    if body {
        let _ = stream.write_all(&bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_args_table() {
        // (row name, flags, verb, expected (profile dir, address, --open) or a usage error)
        type Case<'a> = (
            &'a str,
            &'a [&'a str],
            Verb,
            Option<(&'a str, &'a str, bool)>,
        );
        let cases: [Case; 14] = [
            (
                "run defaults",
                &[],
                Verb::Run,
                Some(("debug", "127.0.0.1:8080", false)),
            ),
            (
                "build defaults",
                &[],
                Verb::Build,
                Some(("debug", "127.0.0.1:8080", false)),
            ),
            (
                "run release",
                &["--release"],
                Verb::Run,
                Some(("release", "127.0.0.1:8080", false)),
            ),
            (
                "build release",
                &["--release"],
                Verb::Build,
                Some(("release", "127.0.0.1:8080", false)),
            ),
            (
                "port",
                &["--port", "9000"],
                Verb::Run,
                Some(("debug", "127.0.0.1:9000", false)),
            ),
            (
                "LAN host",
                &["--host", "0.0.0.0"],
                Verb::Run,
                Some(("debug", "0.0.0.0:8080", false)),
            ),
            (
                "IPv6 host",
                &["--host", "::1"],
                Verb::Run,
                Some(("debug", "[::1]:8080", false)),
            ),
            (
                "every flag",
                &[
                    "--open",
                    "--port",
                    "1234",
                    "--release",
                    "--host",
                    "192.168.1.2",
                ],
                Verb::Run,
                Some(("release", "192.168.1.2:1234", true)),
            ),
            ("port without number", &["--port"], Verb::Run, None),
            ("port not a number", &["--port", "web"], Verb::Run, None),
            ("port out of range", &["--port", "70000"], Verb::Run, None),
            ("host a name", &["--host", "localhost"], Verb::Run, None),
            (
                "build takes no port",
                &["--port", "9000"],
                Verb::Build,
                None,
            ),
            ("unknown flag", &["--fast"], Verb::Run, None),
        ];
        for (name, args, verb, want) in cases {
            let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            let got = parse_args(verb, &args)
                .map(|a| (a.profile.row().dir, a.addr.to_string(), a.open))
                .map_err(|e| e.variant());
            let want = want
                .map(|(profile, addr, open)| (profile, addr.to_string(), open))
                .ok_or_else(|| "Usage".to_string());
            assert_eq!(got, want, "{name}");
        }
    }

    #[test]
    fn route_table() {
        let file = |path: &str, body| Reply::File {
            path: path.into(),
            body,
        };
        let cases = [
            (
                "root is the page",
                "GET / HTTP/1.1",
                file("index.html", true),
            ),
            (
                "a file",
                "GET /pkg/hello_bg.wasm HTTP/1.1",
                file("pkg/hello_bg.wasm", true),
            ),
            (
                "query ignored",
                "GET /frame.html?name=same HTTP/1.1",
                file("frame.html", true),
            ),
            (
                "query on the root",
                "GET /?offset&animate HTTP/1.1",
                file("index.html", true),
            ),
            (
                "fragment ignored",
                "GET /index.html#x HTTP/1.1",
                file("index.html", true),
            ),
            (
                "directory is its index",
                "GET /docs/ HTTP/1.1",
                file("docs/index.html", true),
            ),
            (
                "HEAD has no body",
                "HEAD / HTTP/1.1",
                file("index.html", false),
            ),
            (
                "parent refused",
                "GET /../Cargo.toml HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "nested parent refused",
                "GET /pkg/../../x HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "dot segment refused",
                "GET /./index.html HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "double slash refused",
                "GET //etc/passwd HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "backslash refused",
                "GET /..\\x HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "percent-encoded name decoded",
                "GET /my%20frame.html HTTP/1.1",
                file("my frame.html", true),
            ),
            (
                "Windows drive path refused",
                "GET /C:/Windows/win.ini HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "drive-relative path refused",
                "GET /C:x HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "UNC-style double slash refused",
                "GET //x HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "encoded parent refused",
                "GET /%2e%2e/x HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "encoded slash and parent refused",
                "GET /pkg%2f..%2f..%2fx HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "encoded backslash refused",
                "GET /..%5cx HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "encoded NUL refused",
                "GET /index.html%00 HTTP/1.1",
                Reply::Error(Status::NotFound),
            ),
            (
                "bad escape",
                "GET /a%zz HTTP/1.1",
                Reply::Error(Status::BadRequest),
            ),
            (
                "truncated escape",
                "GET /a%2 HTTP/1.1",
                Reply::Error(Status::BadRequest),
            ),
            (
                "escape that is not UTF-8",
                "GET /%ff HTTP/1.1",
                Reply::Error(Status::BadRequest),
            ),
            (
                "POST refused",
                "POST / HTTP/1.1",
                Reply::Error(Status::MethodNotAllowed),
            ),
            (
                "absolute URL refused",
                "GET http://x/ HTTP/1.1",
                Reply::Error(Status::BadRequest),
            ),
            ("garbage", "hello", Reply::Error(Status::BadRequest)),
            ("empty", "", Reply::Error(Status::BadRequest)),
        ];
        for (name, line, want) in cases {
            assert_eq!(route(line), want, "{name}");
        }
    }

    #[test]
    fn not_modified_table() {
        // (row name, If-None-Match, whether the file tagged W/"1d-2a" is a 304)
        let cases = [
            ("same tag", r#"W/"1d-2a""#, true),
            ("strong form of the tag", r#""1d-2a""#, true),
            ("one of a list", r#""x", W/"1d-2a""#, true),
            ("any", "*", true),
            ("rebuilt file", r#"W/"1d-2b""#, false),
            ("another tag", r#""1d""#, false),
            ("empty", "", false),
        ];
        for (name, if_none_match, want) in cases {
            assert_eq!(not_modified(if_none_match, r#"W/"1d-2a""#), want, "{name}");
        }
    }

    #[test]
    fn mime_type_table() {
        let cases = [
            ("pkg/hello_bg.wasm", "application/wasm"),
            ("pkg/hello.js", "text/javascript; charset=utf-8"),
            ("index.html", "text/html; charset=utf-8"),
            ("manifest.json", "application/json"),
            ("favicon.svg", "image/svg+xml"),
            ("FONT.TTF", "font/ttf"),
            ("README", DEFAULT_MIME),
            ("archive.tar.zst", DEFAULT_MIME),
        ];
        for (path, want) in cases {
            assert_eq!(mime_type(path), want, "{path}");
        }
    }

    #[test]
    fn page_url_table() {
        // (address, app arguments after `--`, page URL)
        let cases: [(&str, &[&str], &str); 11] = [
            ("127.0.0.1:8080", &[], "http://127.0.0.1:8080/"),
            ("0.0.0.0:9000", &[], "http://127.0.0.1:9000/"),
            ("[::]:80", &[], "http://[::1]:80/"),
            ("192.168.1.2:8080", &[], "http://192.168.1.2:8080/"),
            (
                "127.0.0.1:8080",
                &["offset"],
                "http://127.0.0.1:8080/?offset",
            ),
            (
                "127.0.0.1:8080",
                &["offset", "view=x"],
                "http://127.0.0.1:8080/?offset&view=x",
            ),
            (
                "127.0.0.1:8080",
                &["view=a b&c"],
                "http://127.0.0.1:8080/?view=a%20b%26c",
            ),
            (
                "127.0.0.1:8080",
                &["a=b=c"],
                "http://127.0.0.1:8080/?a=b%3Dc",
            ),
            (
                "127.0.0.1:8080",
                &["&calc", "x="],
                "http://127.0.0.1:8080/?%26calc&x=",
            ),
            (
                "127.0.0.1:8080",
                &["title=Grüße"],
                "http://127.0.0.1:8080/?title=Gr%C3%BC%C3%9Fe",
            ),
            (
                "127.0.0.1:8080",
                &["q=\"x\"|<y>^%"],
                "http://127.0.0.1:8080/?q=%22x%22%7C%3Cy%3E%5E%25",
            ),
        ];
        for (addr, app, want) in cases {
            let addr: SocketAddr = addr.parse().expect("test address");
            let app: Vec<String> = app.iter().map(|s| s.to_string()).collect();
            assert_eq!(page_url(addr, &app), want, "{addr} {app:?}");
        }
    }

    fn web() -> Web {
        Web {
            title: "Tom & \"Jerry\"".into(),
            background: "#102030".into(),
            index: None,
            assets: Vec::new(),
        }
    }

    #[test]
    fn site_files_table() {
        let own = "<title>{{title}}</title><script type=module>import init from \"./pkg/{{lib}}.js\"; `${x}`</script>";
        type Case<'a> = (
            &'a str,
            Option<&'a str>,
            bool,
            &'a [&'a str],
            Result<&'a [&'a str], &'a str>,
        );
        // (row name, own index, icon, asset names, expected file paths or error variant)
        let cases: [Case; 6] = [
            (
                "template, no icon",
                None,
                false,
                &[],
                Ok(&["index.html", "manifest.json"]),
            ),
            (
                "icon",
                None,
                true,
                &[],
                Ok(&["index.html", "manifest.json", "favicon.svg"]),
            ),
            (
                "own index and an asset",
                Some(own),
                false,
                &["frame.html"],
                Ok(&["index.html", "manifest.json", "frame.html"]),
            ),
            (
                "asset named index.html",
                None,
                false,
                &["index.html"],
                Err("AssetClash"),
            ),
            (
                "asset named like the icon",
                None,
                true,
                &["favicon.svg"],
                Err("AssetClash"),
            ),
            ("asset named pkg", None, false, &["pkg"], Err("AssetClash")),
        ];
        for (name, index, icon, assets, want) in cases {
            let assets = assets
                .iter()
                .map(|a| (a.to_string(), b"x".to_vec()))
                .collect();
            let icons = icon
                .then(|| svg_icon(b"<svg/>".to_vec()))
                .into_iter()
                .collect();
            let got = site_files(
                &web(),
                "hello",
                index.map(String::from),
                icons,
                None,
                assets,
            );
            let paths = got
                .as_ref()
                .map(|files| files.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>())
                .map_err(|e| e.variant());
            let want = want.map(|paths| paths.to_vec()).map_err(String::from);
            assert_eq!(paths, want, "{name}");
            let texts = got
                .iter()
                .flatten()
                .map(|(path, bytes)| (path.as_str(), String::from_utf8_lossy(bytes).into_owned()));
            template::assert_filled(name, texts, "Tom & \"");
        }
    }

    #[test]
    fn template_contents() -> Result<(), CliError> {
        let page = |icon: bool| -> Result<(String, String), CliError> {
            let icons = icon.then(|| svg_icon(Vec::new())).into_iter().collect();
            let files = site_files(&web(), "hello", None, icons, None, Vec::new())?;
            let text = |i: usize| String::from_utf8_lossy(&files[i].1).into_owned();
            Ok((text(0), text(1)))
        };
        let (index, manifest) = page(true)?;
        // (row name, file, text it must hold)
        let cases = [
            (
                "loader imports the cdylib's glue",
                &index,
                r#"import init from "./pkg/hello.js";"#,
            ),
            (
                "viewport covers the safe area",
                &index,
                "viewport-fit=cover",
            ),
            (
                "title escaped for HTML",
                &index,
                "<title>Tom &amp; &quot;Jerry&quot;</title>",
            ),
            ("background in the page", &index, "background: #102030;"),
            ("favicon linked", &index, r#"href="favicon.svg""#),
            (
                "Flutter credit",
                &index,
                "Copyright 2014 The Flutter Authors",
            ),
            (
                "manifest name is JSON",
                &manifest,
                r#""name": "Tom & \"Jerry\"","#,
            ),
            (
                "manifest colour",
                &manifest,
                r##""theme_color": "#102030","##,
            ),
        ];
        for (name, file, text) in cases {
            assert!(file.contains(text), "{name}: {file}");
        }
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest).map_err(|e| CliError::Metadata(e.to_string()))?;
        assert_eq!(manifest["icons"][0]["src"], "favicon.svg", "manifest icon");
        let (index, manifest) = page(false)?;
        assert!(!index.contains("favicon"), "no icon, no favicon link");
        let manifest: serde_json::Value =
            serde_json::from_str(&manifest).map_err(|e| CliError::Metadata(e.to_string()))?;
        assert_eq!(
            manifest["icons"],
            serde_json::json!([]),
            "no icon, no manifest icons"
        );
        Ok(())
    }

    #[test]
    fn bindgen_version_table() {
        let metadata = |versions: &[&str]| -> Metadata {
            let packages: Vec<serde_json::Value> = versions
                .iter()
                .map(|v| serde_json::json!({ "name": "wasm-bindgen", "version": v, "manifest_path": "/m", "targets": [] }))
                .chain([serde_json::json!({ "name": "hello", "version": "0.1.0", "manifest_path": "/h", "targets": [] })])
                .collect();
            serde_json::from_value(
                serde_json::json!({ "packages": packages, "target_directory": "/t" }),
            )
            .expect("test metadata")
        };
        let cases: [(&str, &[&str], Result<&str, &str>); 3] = [
            ("one version", &["0.2.130"], Ok("0.2.130")),
            ("no wasm-bindgen", &[], Err("NoWasmBindgen")),
            (
                "two versions",
                &["0.2.120", "0.2.130"],
                Err("SeveralWasmBindgens"),
            ),
        ];
        for (name, versions, want) in cases {
            let got = bindgen_version(&metadata(versions), "hello").map_err(|e| e.variant());
            assert_eq!(got, want.map(String::from).map_err(String::from), "{name}");
        }
    }

    #[test]
    fn cli_version_table() {
        let cases = [
            ("release", "wasm-bindgen 0.2.130\n", Some("0.2.130")),
            (
                "with a commit",
                "wasm-bindgen 0.2.130 (abc123)\n",
                Some("0.2.130"),
            ),
            ("another tool", "wasm-pack 0.13.1\n", None),
            ("nothing", "", None),
        ];
        for (name, stdout, want) in cases {
            assert_eq!(cli_version(stdout).as_deref(), want, "{name}");
        }
    }
}
