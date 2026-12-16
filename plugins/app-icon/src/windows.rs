//! Windows: the taskbar button's progress, through `ITaskbarList3`. The long-press actions are GPUI's jump list (lib.rs).

use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{ITaskbarList3, TBPF_NOPROGRESS, TBPF_NORMAL, TaskbarList};

use crate::Error;
use crate::bridge::Answer;

/// Nothing to close.
pub(crate) struct Open;

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    window: Option<&Window>,
) -> Result<Open, Error> {
    if name != "set_progress" {
        return Err(Error::NotAvailable);
    }
    let window = window.ok_or_else(|| Error::Failed("progress needs a window".into()))?;
    let handle = HasWindowHandle::window_handle(window).map(|handle| handle.as_raw());
    let Ok(RawWindowHandle::Win32(handle)) = handle else {
        return Err(Error::Failed("the app's window is gone".into()));
    };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    let fraction = argument.and_then(|text| text.parse::<f32>().ok());
    // The calls belong to the thread that runs the window: GPUI's main thread, here.
    let set = || -> windows::core::Result<()> {
        // SAFETY: the window's handle is live while `window` is borrowed, and the taskbar COM object is made and used here.
        unsafe {
            let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
            match fraction {
                Some(fraction) => {
                    list.SetProgressState(hwnd, TBPF_NORMAL)?;
                    list.SetProgressValue(hwnd, (fraction * 1000.) as u64, 1000)
                }
                None => list.SetProgressState(hwnd, TBPF_NOPROGRESS),
            }
        }
    };
    send.send(
        set()
            .map(|()| "done".to_owned())
            .map_err(|error| Error::Failed(error.message())),
    )
    .ok();
    Ok(Open)
}

/// Windows has no events of its own here.
pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    Err(Error::NotAvailable)
}
