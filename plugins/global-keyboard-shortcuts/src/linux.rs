//! Linux: global-hotkey under X11, the portal under Wayland (X11 programs on Wayland get no global keys).

use parallax::gpui::{App, Task};

use crate::Error;
use crate::{native, portal};

pub(crate) enum Handle {
    #[allow(dead_code, reason = "held for its Drop")]
    X11(native::Handle),
    #[allow(dead_code, reason = "held for its Drop")]
    Portal(portal::Handle),
}

/// Whether this session is Wayland.
fn on_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland")
        || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

pub(crate) fn register_task(
    accelerator: &str,
    description: &str,
    cx: &App,
) -> Task<Result<(String, Handle), Error>> {
    match on_wayland() {
        true => {
            let registered = portal::register_task(accelerator, description, cx);
            cx.spawn(async move |_| {
                registered
                    .await
                    .map(|(id, handle)| (id, Handle::Portal(handle)))
            })
        }
        false => {
            Task::ready(native::register(accelerator).map(|(id, handle)| (id, Handle::X11(handle))))
        }
    }
}
