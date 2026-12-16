//! What Live Activities and home-screen widgets share: the [`Surface`] tree an app describes in Rust, the renderers
//! that draw it outside the app (the `ParallaxSurfaces` iPhone extension in apple/extension, RemoteViews in
//! android/java/.../Surface.java), and its buttons, which run an `AppAction` in the app without opening it. It asks the
//! person, a store or Apple for nothing; it adds the second iPhone program (README.md). Apps use it through
//! `parallax-live-activities` and `parallax-home-screen-widgets`.

pub mod surface;

// One module per target, each with `listen`: hears the renderers' button presses.
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(
    not(any(target_os = "ios", target_os = "android")),
    path = "unsupported.rs"
)]
mod platform;

use std::cell::RefCell;

use parallax::gpui::{App, AsyncApp};
use parallax::{AppOpened, OpenedBy};

pub use surface::{
    Align, Length, Surface, SurfaceColour, column, image, progress, row, symbol, text, timer,
};

/// The buttons' one state.
enum Buttons {
    /// Before [`listen_for_buttons`]: presses (action, payload) waiting for it.
    NotListening {
        presses: Vec<(String, String)>,
    },
    Listening {
        cx: AsyncApp,
    },
}

thread_local! {
    // It is const; clippy's lint misreads it on Android.
    #[allow(clippy::missing_const_for_thread_local)]
    static BUTTONS: RefCell<Buttons> = const { RefCell::new(Buttons::NotListening { presses: Vec::new() }) };
}

/// At launch, from the crates that draw surfaces (their `init`): surface buttons run their actions from now on, and the
/// presses that came before run now. `NotListening → Listening`; called again, nothing happens.
pub fn listen_for_buttons(cx: &mut App) {
    let presses = BUTTONS.with_borrow_mut(|buttons| match buttons {
        Buttons::Listening { .. } => None,
        Buttons::NotListening { presses } => {
            let presses = std::mem::take(presses);
            *buttons = Buttons::Listening { cx: cx.to_async() };
            Some(presses)
        }
    });
    let Some(presses) = presses else {
        return;
    };
    platform::listen();
    for (action, payload) in presses {
        button_pressed(&action, payload, cx);
    }
}

/// A surface button was pressed: on GPUI's next turn once the app listens, else when it does. The platforms' callbacks
/// call it.
#[cfg_attr(not(any(target_os = "ios", target_os = "android")), allow(dead_code))]
pub(crate) fn press(action: String, payload: String) {
    let listening = BUTTONS.with_borrow_mut(|buttons| match buttons {
        Buttons::NotListening { presses } => {
            presses.push((action.clone(), payload.clone()));
            None
        }
        Buttons::Listening { cx } => Some(cx.clone()),
    });
    // On GPUI's next turn: a press may be handed over from inside a call the app made (SurfacePress.heard).
    if let Some(cx) = listening {
        cx.spawn(async move |cx| cx.update(|cx| button_pressed(&action, payload, cx)))
            .detach();
    }
}

/// A surface button named `action` was pressed, the app running with or without a window: the press comes in the one
/// way in (`AppOpened { by: Widget, page: <action name> }`, `payload` when not empty), and the action, built by name,
/// is dispatched.
fn button_pressed(action: &str, payload: String, cx: &mut App) {
    let opened = AppOpened::new(OpenedBy::Widget).page(action);
    let opened = match payload.is_empty() {
        true => opened,
        false => opened.payload(payload),
    };
    parallax::deliver_app_opened(cx, opened);
    match cx.build_action(action, None) {
        Ok(built) => cx.dispatch_action(built.as_ref()),
        Err(error) => log::warn!("surface button: no action {action}: {error}"),
    }
}
