//! {{class}}: a button that counts taps. `launch` and `open_window` run on every target: main.rs on desktop and iOS,
//! `android_main!` on Android, `start` on the web (which loads a fallback font; add your own with
//! `cx.text_system().add_fonts` before drawing text).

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

#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init(); // panic hook and console logger
    let started = parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    });
    if let Err(error) = started { log::error!("no web platform: {error}"); }
}
