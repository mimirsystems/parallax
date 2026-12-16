//! Keyboard shortcuts that work while another app is in front. One call, one shortcut; dropping what it returns lets
//! the shortcut go. What each desktop does: README.md.

mod error;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod native;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod unsupported;

/// One file per target, with the same `Handle` and `register_task`.
#[cfg(target_os = "linux")]
use linux as target;
#[cfg(any(windows, target_os = "macos"))]
use native as target;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
use unsupported as target;

pub use error::Error;

use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::{LazyLock, Mutex, PoisonError};

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::StreamExt;
use parallax::gpui::{App, Task};

type Callback = Box<dyn FnMut(&mut App)>;

/// The ids of shortcuts that were pressed, from whichever thread the OS or the portal reports on; read on the main
/// thread by the one pump.
struct Events {
    sender: UnboundedSender<String>,
    receiver: Mutex<Option<UnboundedReceiver<String>>>,
}
static EVENTS: LazyLock<Events> = LazyLock::new(|| {
    let (sender, receiver) = unbounded();
    Events {
        sender,
        receiver: Mutex::new(Some(receiver)),
    }
});

thread_local! {
    /// Main thread only: what each shortcut does.
    static CALLBACKS: RefCell<HashMap<String, Callback>> = RefCell::new(HashMap::new());
    /// The pump, for the rest of the run once the first shortcut is made.
    // Clippy flags even the `const` form on Android (a false positive on this toolchain, as in parallax-android).
    #[allow(clippy::missing_const_for_thread_local)]
    static PUMP: RefCell<Option<Task<()>>> = const { RefCell::new(None) };
}

/// A backend says the shortcut `id` was pressed.
#[cfg_attr(
    not(any(windows, target_os = "macos", target_os = "linux")),
    allow(dead_code, reason = "no backend")
)]
pub(crate) fn emit(id: String) {
    EVENTS.sender.unbounded_send(id).ok();
}

/// Starts the pump if it is not running.
fn ensure_pump(cx: &mut App) {
    PUMP.with(|pump| {
        let mut pump = pump.borrow_mut();
        if pump.is_some() {
            return;
        }
        let receiver = EVENTS
            .receiver
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(mut receiver) = receiver else { return };
        *pump = Some(cx.spawn(async move |cx| {
            while let Some(id) = receiver.next().await {
                // The callback is taken out while it runs, so it may make or drop shortcuts itself.
                let taken = CALLBACKS.with(|callbacks| callbacks.borrow_mut().remove(&id));
                if let Some(mut callback) = taken {
                    cx.update(|cx| callback(cx));
                    CALLBACKS.with(|callbacks| {
                        callbacks.borrow_mut().entry(id).or_insert(callback);
                    });
                }
            }
        }));
    });
}

/// A shortcut that works while it lives. Dropping it lets the shortcut go. It stays on the main thread.
pub struct GlobalShortcut {
    id: String,
    _handle: target::Handle,
    main_thread: PhantomData<*const ()>,
}

impl Drop for GlobalShortcut {
    fn drop(&mut self) {
        CALLBACKS.with(|callbacks| callbacks.borrow_mut().remove(&self.id));
    }
}

/// Makes `accelerator` (`Ctrl+Shift+K`, `CmdOrCtrl+Alt+Space`: modifiers `Ctrl`, `Alt`, `Shift`, `Super` or `Cmd`,
/// `CmdOrCtrl`; then one key) a shortcut that calls `on_pressed` on the main thread, whichever app is in front.
/// `description` is what a desktop that asks the person (Wayland's) shows. Call it on the main thread.
///
/// Errors: [`Error::BadAccelerator`], [`Error::TakenByAnotherApp`], [`Error::Refused`], [`Error::NotAvailable`].
pub fn register_global_shortcut(
    accelerator: &str,
    description: &str,
    on_pressed: impl FnMut(&mut App) + 'static,
    cx: &mut App,
) -> Task<Result<GlobalShortcut, Error>> {
    let registered = target::register_task(accelerator, description, cx);
    let mut on_pressed = Some(Box::new(on_pressed) as Callback);
    cx.spawn(async move |cx| {
        let (id, handle) = registered.await?;
        let callback = on_pressed.take();
        cx.update(|cx| {
            ensure_pump(cx);
            if let Some(callback) = callback {
                CALLBACKS.with(|callbacks| callbacks.borrow_mut().insert(id.clone(), callback));
            }
        });
        Ok(GlobalShortcut {
            id,
            _handle: handle,
            main_thread: PhantomData,
        })
    })
}
