//! Windows, macOS and Linux with X11, through global-hotkey.

use std::cell::OnceCell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Once;

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
#[cfg(not(target_os = "linux"))]
use parallax::gpui::{App, Task};

use crate::Error;

thread_local! {
    /// The manager lives on the main thread, where it was made (a Mac needs that), for the whole run.
    static MANAGER: OnceCell<GlobalHotKeyManager> = const { OnceCell::new() };
}
static HANDLER: Once = Once::new();

/// The registration, undone on drop. It stays on the main thread (`PhantomData<Rc<()>>`,
/// not `*const ()`, is what actually makes it `!Send`).
pub(crate) struct Handle {
    hotkey: HotKey,
    main_thread: PhantomData<Rc<()>>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        MANAGER.with(|manager| {
            if let Some(manager) = manager.get() {
                // Nothing to do if the OS has already let it go.
                manager.unregister(self.hotkey).ok();
            }
        });
    }
}

fn failed(error: global_hotkey::Error) -> Error {
    match error {
        global_hotkey::Error::AlreadyRegistered(_) => Error::TakenByAnotherApp,
        global_hotkey::Error::HotKeyParseError(error) => Error::BadAccelerator(error.to_string()),
        error => Error::Failed(error.to_string()),
    }
}

/// An accelerator as global-hotkey reads it.
pub(crate) fn parse(accelerator: &str) -> Result<HotKey, Error> {
    HotKey::from_str(accelerator).map_err(|error| Error::BadAccelerator(error.to_string()))
}

/// Registers on the main thread; the id is what [`crate::emit`] is given when the shortcut is pressed.
pub(crate) fn register(accelerator: &str) -> Result<(String, Handle), Error> {
    let hotkey = parse(accelerator)?;
    HANDLER.call_once(|| {
        GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
            if event.state() == HotKeyState::Pressed {
                crate::emit(event.id().to_string());
            }
        }));
    });
    MANAGER.with(|manager| {
        if manager.get().is_none() {
            manager
                .set(GlobalHotKeyManager::new().map_err(failed)?)
                .ok();
        }
        match manager.get() {
            Some(manager) => manager.register(hotkey).map_err(failed),
            None => Err(Error::Failed("no hotkey manager".into())),
        }
    })?;
    Ok((
        hotkey.id().to_string(),
        Handle {
            hotkey,
            main_thread: PhantomData,
        },
    ))
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn register_task(
    accelerator: &str,
    _description: &str,
    _cx: &App,
) -> Task<Result<(String, Handle), Error>> {
    Task::ready(register(accelerator))
}
