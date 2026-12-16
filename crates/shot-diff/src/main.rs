//! shot-diff's command line (docs/shot-diff.md), for scripts/looks-checks.py and the goldens:
//!
//!   shot-diff compare <a.png> <b.png> [--rect x,y,w,h] [--rect-b x,y,w,h] [--mask x,y,w,h]… [--depth r,g,b]
//!       [--diff <out.png>]
//!       crops a by --rect and b by --rect-b (default: --rect; none: whole images), cuts both to their common size
//!       about their centres, masks --mask rects (in a's pixels, relative to the image), prints the metrics as one
//!       JSON line and writes pixelmatch's diff image to --diff; --depth shows both at that many bits per channel
//!   shot-diff stable --out <png> [--threshold t] -- <command…>
//!       runs the command (its stdout a PNG or touch-inject raw screenshot) until two consecutive screenshots match
//!       (Playwright's rule, `stable`), writes the second as a PNG, prints how many tries it took; exits 1 when the
//!       screen never stood still
//!
//! Exit codes: 0 done, 1 not stable, 2 bad usage or unreadable images.

use std::{process::Command, process::ExitCode, thread};

use shot_diff::{
    Image, Rect, centred, metrics, pixelmatch,
    stable::{Capture, Comparator},
};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("compare") => compare(&args[1..]),
        Some("stable") => stable(&args[1..]),
        _ => Err("usage: shot-diff compare <a.png> <b.png> [options] | shot-diff stable --out <png> -- <command…>".into()),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            eprintln!("shot-diff: {message}");
            ExitCode::from(2)
        }
    }
}

fn read(path: &str) -> Result<Image, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Image::decode(&bytes).map_err(|e| format!("{path}: {e}"))
}

fn rect(text: &str) -> Result<Rect, String> {
    let parts: Vec<u32> = text
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|e| format!("{text}: {e}"))?;
    match parts[..] {
        [x, y, width, height] => Ok(Rect {
            x,
            y,
            width,
            height,
        }),
        _ => Err(format!("{text}: a rect is x,y,width,height")),
    }
}

/// `--name value` pairs, in order; a flag given twice gives two pairs.
fn pairs(args: &[String]) -> Result<Vec<(&str, &str)>, String> {
    args.chunks(2)
        .map(|pair| match pair {
            [name, value] if name.starts_with("--") => Ok((name.as_str(), value.as_str())),
            _ => Err(format!("expected --name value, got {pair:?}")),
        })
        .collect()
}

fn compare(args: &[String]) -> Result<ExitCode, String> {
    let [a, b, rest @ ..] = args else {
        return Err("compare takes two images".into());
    };
    let (a, b) = (read(a)?, read(b)?);
    let whole = |image: &Image| Rect {
        x: 0,
        y: 0,
        width: image.width,
        height: image.height,
    };
    let (mut rect_a, mut rect_b, mut masks, mut diff, mut depth) =
        (None, None, Vec::new(), None, None);
    for (name, value) in pairs(rest)? {
        match name {
            "--rect" => rect_a = Some(rect(value)?),
            "--rect-b" => rect_b = Some(rect(value)?),
            "--mask" => masks.push(rect(value)?),
            "--diff" => diff = Some(value.to_string()),
            "--depth" => {
                let bits: Vec<u32> = value
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()
                    .map_err(|e| format!("--depth {value}: {e}"))?;
                depth = match bits[..] {
                    [r, g, b] if [r, g, b].iter().all(|b| (4..=8).contains(b)) => Some([r, g, b]),
                    _ => return Err(format!("--depth {value}: give r,g,b bits, 4 to 8 each")),
                }
            }
            _ => return Err(format!("compare: no option {name}")),
        }
    }
    let rect_a = rect_a.unwrap_or_else(|| whole(&a));
    let rect_b = rect_b.unwrap_or(rect_a);
    let (width, height) = (
        rect_a.width.min(rect_b.width),
        rect_a.height.min(rect_b.height),
    );
    let (crop_a, crop_b) = (
        centred(rect_a, width, height),
        centred(rect_b, width, height),
    );
    // Crops are validated before the mask is sliced by them below.
    let crop_a_img = a.crop(crop_a).map_err(|e| e.to_string())?;
    let crop_b_img = b.crop(crop_b).map_err(|e| e.to_string())?;
    // Masks are in a's image pixels: masked on the whole image, then cut as a is.
    let mask = (!masks.is_empty()).then(|| {
        let full = a.mask(&masks);
        (crop_a.y..crop_a.y + crop_a.height)
            .flat_map(|y| {
                let start = (y * a.width + crop_a.x) as usize;
                full[start..start + crop_a.width as usize].to_vec()
            })
            .collect::<Vec<u8>>()
    });
    let shown = |image: Image| match depth {
        Some(bits) => image.at_depth(bits),
        None => image,
    };
    let a = shown(crop_a_img);
    let b = shown(crop_b_img);
    let measured = metrics(&a, &b, mask.as_deref()).map_err(|e| e.to_string())?;
    if let Some(path) = diff {
        let mut out = Image {
            width: a.width,
            height: a.height,
            rgba: vec![0; a.rgba.len()],
        };
        let options = pixelmatch::Options {
            threshold: shot_diff::PIXELMATCH_THRESHOLD,
            ignore_mask: mask.as_deref(),
            ..Default::default()
        };
        pixelmatch::pixelmatch(
            &a.rgba,
            &b.rgba,
            Some(&mut out.rgba),
            a.width as usize,
            a.height as usize,
            &options,
        )
        .map_err(|e| e.to_string())?;
        std::fs::write(&path, out.encode_png().map_err(|e| e.to_string())?)
            .map_err(|e| format!("{path}: {e}"))?;
    }
    println!("{}", measured.to_json());
    Ok(ExitCode::SUCCESS)
}

fn stable(args: &[String]) -> Result<ExitCode, String> {
    let split = args
        .iter()
        .position(|a| a == "--")
        .ok_or("stable: give the capture command after --")?;
    let (options, command) = (&args[..split], &args[split + 1..]);
    let [program, command_args @ ..] = command else {
        return Err("stable: no capture command".into());
    };
    let (mut out, mut threshold) = (None, shot_diff::PIXELMATCH_THRESHOLD);
    for (name, value) in pairs(options)? {
        match name {
            "--out" => out = Some(value.to_string()),
            "--threshold" => {
                threshold = value
                    .parse()
                    .map_err(|e| format!("--threshold {value}: {e}"))?
            }
            _ => return Err(format!("stable: no option {name}")),
        }
    }
    let out = out.ok_or("stable: --out is required")?;
    let comparator = Comparator {
        threshold,
        max_diff_pixels: None,
        max_diff_pixel_ratio: None,
    };
    let mut capture = Capture::new();
    while let Some(wait) = capture.wait() {
        thread::sleep(wait);
        // A failed capture (the tool exits non-zero, or writes no image) is retried, as Playwright retries a failed
        // screenshot.
        let shot = Command::new(program)
            .args(command_args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| Image::decode(&output.stdout).ok());
        capture = capture.take(shot, &comparator).map_err(|e| e.to_string())?;
    }
    match capture {
        Capture::Stable { shot, tries } => {
            std::fs::write(&out, shot.encode_png().map_err(|e| e.to_string())?)
                .map_err(|e| format!("{out}: {e}"))?;
            println!("stable after {tries} tries");
            Ok(ExitCode::SUCCESS)
        }
        Capture::GaveUp { why } => {
            eprintln!("shot-diff: not stable: {why}");
            Ok(ExitCode::from(1))
        }
        Capture::Start { .. } | Capture::Last { .. } => {
            Err("stable: stopped before a result".into())
        }
    }
}
