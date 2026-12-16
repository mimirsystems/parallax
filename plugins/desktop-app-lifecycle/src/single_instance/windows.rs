//! Windows: a named mutex says a copy runs; later copies find its hidden window and send their arguments in
//! `WM_COPYDATA`.
//!
//! Ported from tauri-apps/plugins-workspace plugins/single-instance/src/platform_impl/windows.rs @ e469f01. Copyright
//! 2019-2023 Tauri Programme within The Commons Conservancy. Apache-2.0 OR MIT, used under Apache-2.0, see
//! third_party/tauri/LICENSE-APACHE. Dropped: the legacy `|`-separated payload (a format only older Tauri copies
//! send). Changed: the window procedure sends to a channel instead of calling a boxed callback; the second copy
//! answers [`Error::AnotherCopyIsRunning`] instead of exiting.

use futures_channel::mpsc::UnboundedSender;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow,
    FindWindowW, GWL_STYLE, GWLP_USERDATA, GetWindowLongPtrW, GetWindowThreadProcessId,
    RegisterClassExW, SMTO_NORMAL, SendMessageTimeoutW, SetWindowLongPtrW, WM_COPYDATA, WM_CREATE,
    WM_DESTROY, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    WS_OVERLAPPED, WS_POPUP, WS_VISIBLE,
};

use crate::{Error, OtherLaunch};

/// `COPYDATASTRUCT::dwData` of our message: working directory and arguments separated by NUL, no terminator.
const SINGLE_INSTANCE_DATA: usize = 1543;
/// How long a second copy waits for the first to take its arguments.
const FORWARD_TIMEOUT_MS: u32 = 10_000;
/// The most a launch forwards (a working directory and arguments): anything bigger is not one of ours.
const MAX_ARGUMENTS_BYTES: usize = 1 << 20;
/// A first copy publishes the mutex before its window exists: how often (and how far apart) a second copy looks.
const FIND_TRIES: u32 = 40;
const FIND_EVERY: std::time::Duration = std::time::Duration::from_millis(25);

/// Owns the mutex and the hidden window.
pub(crate) struct Lock {
    mutex: isize,
    window: isize,
}

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: both handles were made by `claim` and are released only here.
        unsafe {
            ReleaseMutex(self.mutex as _);
            CloseHandle(self.mutex as _);
            DestroyWindow(self.window as _);
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn claim(app_id: &str, sender: UnboundedSender<OtherLaunch>) -> Result<Lock, Error> {
    let class_name = wide(&format!("{app_id}-sic"));
    let window_name = wide(&format!("{app_id}-siw"));
    let mutex_name = wide(&format!("{app_id}-sim"));
    // SAFETY: the name is NUL-terminated and outlives the call.
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };
    if mutex.is_null() {
        return Err(Error::Failed("the instance mutex could not be made".into()));
    }
    // SAFETY: nothing runs between `CreateMutexW` and this call.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: `mutex` is ours to close; it is not the one the first copy holds.
        unsafe { CloseHandle(mutex) };
        forward_to_first_copy(&class_name, &window_name);
        return Err(Error::AnotherCopyIsRunning);
    }
    let userdata = Box::into_raw(Box::new(sender));
    let window = create_event_target_window(&class_name, &window_name, userdata);
    if window.is_null() {
        // SAFETY: the window was not made, so nothing else holds `userdata`; the mutex is ours.
        unsafe {
            drop(Box::from_raw(userdata));
            ReleaseMutex(mutex);
            CloseHandle(mutex);
        }
        return Err(Error::Failed(
            "the instance window could not be made".into(),
        ));
    }
    Ok(Lock {
        mutex: mutex as _,
        window: window as _,
    })
}

fn forward_to_first_copy(class_name: &[u16], window_name: &[u16]) {
    // SAFETY: the names are NUL-terminated; `cds` and the bytes outlive `SendMessageTimeoutW`, which returns after the
    // first copy has handled the message or timed out.
    unsafe {
        let mut hwnd = std::ptr::null_mut();
        for _ in 0..FIND_TRIES {
            hwnd = FindWindowW(class_name.as_ptr(), window_name.as_ptr());
            if !hwnd.is_null() {
                break;
            }
            std::thread::sleep(FIND_EVERY);
        }
        if hwnd.is_null() {
            return;
        }
        // Windows lets a copy bring its window to the front only if the foreground one allowed it: hand the right over.
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != 0 {
            AllowSetForegroundWindow(pid);
        }
        // Neither a working directory nor an argument holds a NUL on Windows, so it separates them.
        let mut data = std::env::current_dir()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for argument in std::env::args_os() {
            data.push('\0');
            data.push_str(&argument.to_string_lossy());
        }
        let bytes = data.as_bytes();
        let cds = COPYDATASTRUCT {
            dwData: SINGLE_INSTANCE_DATA,
            cbData: bytes.len() as _,
            lpData: bytes.as_ptr() as _,
        };
        SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            0,
            &cds as *const _ as LPARAM,
            SMTO_NORMAL,
            FORWARD_TIMEOUT_MS,
            std::ptr::null_mut(),
        );
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: `GWLP_USERDATA` holds the `Box<UnboundedSender>` leaked by `claim`, set in `WM_CREATE` and freed in
    // `WM_DESTROY`; the messages in between come on the thread that made the window.
    unsafe {
        match msg {
            WM_CREATE => {
                if lparam == 0 {
                    return -1;
                }
                let create = &*(lparam as *const CREATESTRUCTW);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
                0
            }
            WM_COPYDATA => {
                // Any process can find this window by name and send: nothing in `lparam` is trusted.
                if lparam == 0 {
                    return 1;
                }
                let cds = &*(lparam as *const COPYDATASTRUCT);
                if cds.dwData != SINGLE_INSTANCE_DATA || cds.cbData as usize > MAX_ARGUMENTS_BYTES {
                    return 1;
                }
                let bytes = match cds.lpData.is_null() {
                    true => &[][..],
                    false => {
                        std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize)
                    }
                };
                let mut parts = String::from_utf8_lossy(bytes)
                    .split('\0')
                    .map(String::from)
                    .collect::<Vec<_>>()
                    .into_iter();
                let working_directory = parts.next().unwrap_or_default();
                let sender =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const UnboundedSender<OtherLaunch>;
                if let Some(sender) = sender.as_ref() {
                    sender
                        .unbounded_send(OtherLaunch {
                            arguments: parts.collect(),
                            working_directory,
                        })
                        .ok();
                }
                1
            }
            WM_DESTROY => {
                let sender =
                    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut UnboundedSender<OtherLaunch>;
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                if !sender.is_null() {
                    drop(Box::from_raw(sender));
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn create_event_target_window(
    class_name: &[u16],
    window_name: &[u16],
    userdata: *const UnboundedSender<OtherLaunch>,
) -> HWND {
    // SAFETY: the names are NUL-terminated and outlive the calls; `userdata` is what `window_proc` expects.
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: std::ptr::null_mut(),
        };
        RegisterClassExW(&class);
        let hwnd = CreateWindowExW(
            // WS_EX_TOOLWINDOW keeps this window out of the taskbar for good: without it Windows can show it there
            // after hours (Tauri's finding).
            WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            window_name.as_ptr(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            userdata as _,
        );
        if !hwnd.is_null() {
            // Visible so it gets every message; the layered style keeps it from being seen.
            SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_VISIBLE | WS_POPUP) as isize);
        }
        hwnd
    }
}
