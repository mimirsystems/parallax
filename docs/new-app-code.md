# Your first app: the code

The two source files of [new-app.md](new-app.md)'s crate. Every target runs the same `launch` (once per process) and
`open_window`; only the entry point differs ([platform-feel.md](platform-feel.md): each one applies the platform's
feel before your code). `parallax::prelude` holds GPUI's prelude and core types and the common widgets.

`src/main.rs`, the desktop and iOS entry point:

```rust
fn main() -> Result<(), parallax::Error> {
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    parallax::run(|cx| {
        myapp::launch(cx);
        myapp::open_window(cx);
    })
}
```

`src/lib.rs`: a button that counts taps, Android's entry point (`android_main!`: `open_window` once per Activity,
[android-multi-window.md](android-multi-window.md)) and the web's (`start`):

```rust
use parallax::prelude::*;

struct Counter { taps: u32 }

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().flex_col().gap(px(12.)).p(px(24.))
            .child(format!("Tapped {} times", self.taps))
            .child(Button::new("tap").variant(ButtonVariant::Primary).child("Tap").on_click(
                cx.listener(|this, _: &ClickEvent, _, cx| { this.taps += 1; cx.notify(); }),
            ))
    }
}

/// Once per process: the widgets and their theme (no default theme: the app picks, widgets-theme.md).
pub fn launch(cx: &mut App) {
    parallax::widgets::init(cx);
    match parallax::platform::behaviour::device_behaviour() {
        Ok(row) => Theme::neutral(Appearance::Light, &row).set(cx),
        Err(error) => log::error!("no behaviour row: {error}"),
    }
}

pub fn open_window(cx: &mut App) {
    // The window opens asynchronously: detach the task (dropping it cancels the request); failures are logged.
    cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Counter { taps: 0 }))
        .detach_and_log_err(cx);
}

parallax::android_main!(launch, open_window);

/// A browser gives GPUI no system fonts: embed every font you draw with, or the first text draw panics.
#[cfg(target_family = "wasm")]
const FONTS: [&[u8]; 1] = [include_bytes!("../fonts/NotoSans-Regular.ttf")];

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init(); // panic hook and console logger
    let started = parallax::run(|cx| {
        let fonts = FONTS.iter().map(|font| (*font).into()).collect();
        if let Err(error) = cx.text_system().add_fonts(fonts) { log::error!("no fonts: {error:#}"); }
        launch(cx);
        open_window(cx);
    });
    if let Err(error) = started { log::error!("no web platform: {error}"); }
}
```

A window that hosts overlays (popovers, menus, dialogs, toasts) wraps its view in `Root`: [widgets.md](widgets.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
