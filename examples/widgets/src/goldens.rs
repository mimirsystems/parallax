//! Gate 10 level 2 (docs/looks-checks.md): the Gallery screen rendered headless in every look and appearance
//! (wgpu's headless renderer, Noto Sans only) and compared with the committed goldens of our own output in
//! examples/widgets/goldens/, by Playwright's comparator rule (pixelmatch 0.1, at most 0.1 % of the pixels differ).
//! Each render and its diff land in target/looks-checks/goldens/; `scripts/looks-checks.sh host --bless` copies
//! the renders over the goldens after a change meant to alter them. Ignored by `cargo test`: the render depends on
//! the Vulkan driver, so `scripts/looks-checks.sh host` runs it on lavapipe, as CI's essentials job does.

#![allow(
    clippy::expect_used,
    reason = "a test: a render that cannot be made or read should stop it"
)]

use std::path::PathBuf;

use parallax::gpui::{AppContext as _, px, size};
use parallax::platform::{Target, behaviour::behaviour};
use parallax::widgets::{Appearance, Root};
use shot_diff::{Image, stable::Comparator};

use crate::{
    Demo, launch,
    options::{APPEARANCES, LOOKS, Options},
    screens::SCREENS,
};

/// The goldens' window: the desktop window's size (lib.rs `open_window`).
const WINDOW: (f32, f32) = (420., 720.);
/// The plan's level 2 rule: pixelmatch at 0.1, at most 0.1 % of the pixels differ.
const RULE: Comparator = Comparator {
    threshold: 0.1,
    max_diff_pixels: None,
    max_diff_pixel_ratio: Some(0.001),
};
/// How many 16 ms frames are drawn before the shot: longer than any theme transition (checks.rs `SETTLE`).
const FRAMES: usize = 63;

fn dir(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// The Gallery in one look and appearance, as the window shows it.
fn render(look: usize, appearance: Appearance) -> Image {
    let font = include_bytes!("../../hello/fonts/NotoSans-Regular.ttf");
    let mut cx = a11y_table::headless::app(vec![font.as_slice().into()], "Noto Sans")
        .expect("a headless app");
    let row = *behaviour(Some(Target::Linux)).expect("every target has a behaviour row");
    let options = Options {
        look,
        appearance,
        page: None,
    };
    cx.update(|cx| {
        launch(cx);
        options.theme(appearance, &row).set(cx);
    });
    let gallery = SCREENS
        .iter()
        .position(|s| s.tab == "tab-gallery")
        .expect("the Gallery is a screen");
    let window = cx
        .open_window(size(px(WINDOW.0), px(WINDOW.1)), |window, cx| {
            let demo = cx.new(|cx| {
                let mut demo = Demo::new(row, options, window, cx);
                demo.shown = gallery;
                demo
            });
            cx.new(|cx| Root::new(demo, window, cx))
        })
        .expect("a headless window");
    for _ in 0..FRAMES {
        cx.advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .expect("the window draws");
    }
    let shot = cx
        .capture_screenshot(window.into())
        .expect("a render: is a Vulkan driver installed?");
    let size = shot.size();
    let mut rgba = shot.into_bytes();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Image {
        width: size.width.0 as u32,
        height: size.height.0 as u32,
        rgba,
    }
}

#[test]
#[ignore = "renders through Vulkan: scripts/looks-checks.sh host runs it on lavapipe"]
fn gallery_goldens() {
    let out = dir("../../target/looks-checks/goldens");
    std::fs::create_dir_all(&out).expect("target/ is writable");
    let mut failed = Vec::new();
    for (look, (look_name, _)) in LOOKS.iter().enumerate() {
        for (appearance_name, appearance) in APPEARANCES {
            let name = format!("{look_name}-{appearance_name}.png");
            let actual = render(look, appearance);
            std::fs::write(out.join(&name), actual.encode_png().expect("a PNG"))
                .expect("target/ is writable");
            let Ok(golden) = std::fs::read(dir("goldens").join(&name)) else {
                failed.push(format!(
                    "{name}: no golden yet (scripts/looks-checks.sh host --bless)"
                ));
                continue;
            };
            let golden = Image::decode(&golden).expect("a golden is a PNG");
            if let Some(why) = RULE.mismatch(&actual, &golden).expect("comparable images") {
                failed.push(format!("{name}: {why}"));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "goldens differ (renders in {}):\n{}",
        out.display(),
        failed.join("\n")
    );
}
