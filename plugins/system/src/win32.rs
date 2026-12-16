// Ported from:
// - longbridge/gpui-kit crates/component/src/native_menu/windows.rs (`show`, `run_menu`, `build_menu`, `hwnd_ptr`)
//   @ 57db94a3eaa74709237dfb37c61e764759b1906e. Copyright GPUI Kit authors. Apache-2.0, see
//   third_party/gpui-kit/LICENSE.
// - tauri-apps/muda src/platform_impl/windows/mod.rs (`init_for_hwnd`, `attach_item`, `menu_subclass_proc`: the menu
//   bar on the window, `WM_COMMAND` through `SetWindowSubclass`, command ids from 1000) and
//   src/accelerator/windows.rs (`write_modifiers`, `named_key_display`, `character_display`) @ muda-v0.22.0.
//   Copyright 2022-2022 Tauri Programme within The Commons Conservancy. Apache-2.0 OR MIT (taken under Apache-2.0), see LICENSE-MUDA.
// - chromium/chromium chrome/browser/webshare/win/show_share_ui_for_window_operation.cc (`Run`,
//   `GetDataTransferManagerHandles`, the 30 s `kMaxExecutionTime`) and share_operation.cc
//   (`PutShareContentInEventArgs`, `PutShareContentInDataPackage`: a blank title, text, web link, files behind a
//   deferral) @ 159.0.8154.59; chrome/browser/ui/views/color_chooser_dialog.cc (`ExecuteOpen`: ChooseColor on its own
//   thread, CC_ANYCOLOR | CC_FULLOPEN | CC_RGBINIT) @ 90.0.4430.212, its last tag. Copyright The Chromium Authors.
//   BSD-3-Clause, see third_party/chromium/LICENSE.
//
// Dropped: GPUI Kit's item icons (GDI+, resvg) and its undocumented uxtheme dark-mode calls; muda's accelerator
// tables (GPUI's own key handling runs the shortcuts, the menu only shows their text), dark menu bar drawing,
// predefined items, icons, per-item updates in place (the bar is rebuilt when the menus change) and its global id
// counter (ids are per bar); Chromium's attachment policy check, its blob-to-stream files (ours are paths) and its
// process-wide custom colours. Added (glue): the presentation token, the action sheet as a menu at its anchor, the
// title-bar probe, dispatching a bar command as a GPUI action.

//! Windows' own UI (docs/system-windows.md): popup, context and action-sheet menus (`TrackPopupMenuEx`), the app's
//! menu bar (an `HMENU` on the window), the colour dialog (`ChooseColorW`) and the share window
//! (`IDataTransferManagerInterop::ShowShareUIForWindow`). Alerts and file dialogs are upstream GPUI's.

#[cfg(any(windows, test))]
use parallax::gpui::{Hsla, Modifiers};
#[cfg(any(windows, test))]
use parallax::widgets::color8;

/// The first menu bar command id: muda's `COMMAND_IDS` range starts here, clear of dialog control ids and zero (a
/// dismissed menu and every separator).
#[cfg(windows)]
const FIRST_COMMAND: usize = 1000;

/// GPUI key name → the label Windows menus show (muda's `named_key_display`); a key not listed shows uppercased when
/// it is one character (`character_display`) and as GPUI names it otherwise (`f5` → `F5`). To extend: a row.
#[cfg(any(windows, test))]
const KEY_LABELS: &[(&str, &str)] = &[
    ("space", "Space"),
    ("enter", "Enter"),
    ("tab", "Tab"),
    ("up", "Up"),
    ("down", "Down"),
    ("left", "Left"),
    ("right", "Right"),
    ("home", "Home"),
    ("end", "End"),
    ("pageup", "PgUp"),
    ("pagedown", "PgDn"),
    ("backspace", "Backspace"),
    ("delete", "Del"),
    ("insert", "Ins"),
    ("escape", "Esc"),
    ("menu", "Menu"),
];

/// A shortcut as a Windows menu row shows it after a tab: `Ctrl+Shift+S` (muda's `write_modifiers` order).
#[cfg(any(windows, test))]
fn accelerator(modifiers: &Modifiers, key: &str) -> String {
    let held = [
        (modifiers.control, "Ctrl+"),
        (modifiers.shift, "Shift+"),
        (modifiers.alt, "Alt+"),
        (modifiers.platform, "Win+"),
    ];
    let mut text: String = held
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, label)| *label)
        .collect();
    match KEY_LABELS.iter().find(|(name, _)| *name == key) {
        Some((_, label)) => text.push_str(label),
        None => text.push_str(&key.to_uppercase()),
    }
    text
}

/// A colour as a `COLORREF` (0x00BBGGRR, Chromium's `SkColorToCOLORREF`, `color8`'s rounding); the alpha is dropped.
#[cfg(any(windows, test))]
fn colorref(colour: Hsla) -> u32 {
    let [r, g, b, _] = color8::to_rgba8(colour);
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

/// A `COLORREF` back as a colour with `initial`'s alpha (the dialog has no opacity: the initial colour's is kept).
#[cfg(any(windows, test))]
fn from_colorref(colorref: u32, initial: Hsla) -> Hsla {
    let [r, g, b] = [0, 8, 16].map(|shift| ((colorref >> shift) & 0xff) as u8);
    let [.., a] = color8::to_rgba8(initial);
    color8::from_rgba8([r, g, b, a])
}

/// A label as a Win32 menu shows it literally: `&` marks a mnemonic there, so a real one is doubled.
#[cfg(any(windows, test))]
fn menu_label(label: &str) -> String {
    label.replace('&', "&&")
}

#[cfg(windows)]
pub(crate) use shell::*;

/// The Win32 and WinRT shell: every OS call, decided by the pure functions above.
#[cfg(windows)]
mod shell {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use futures_channel::{mpsc, oneshot};
    use parallax::gpui::{Action, App, AppContext as _, OwnedMenuItem, Pixels, Point, Window};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::ApplicationModel::DataTransfer::{
        DataPackage, DataRequest, DataRequestDeferral, DataRequestedEventArgs, DataTransferManager,
        TargetApplicationChosenEventArgs,
    };
    use windows::Foundation::{TypedEventHandler, Uri};
    use windows::Storage::{IStorageItem, StorageFile};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::Controls::Dialogs::{
        CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW, CommDlgExtendedError,
    };
    use windows::Win32::UI::Shell::{
        DefSubclassProc, GetWindowSubclass, IDataTransferManagerInterop, RemoveWindowSubclass,
        SetWindowSubclass,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateMenu, CreatePopupMenu, DestroyMenu, DrawMenuBar, GetWindowRect, HMENU,
        MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, PostMessageW,
        SetForegroundWindow, SetMenu, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_TOPALIGN,
        TrackPopupMenuEx, WM_COMMAND, WM_NCDESTROY, WM_NULL,
    };
    use windows::core::{HSTRING, IUnknown, Interface, PCWSTR};

    use super::{FIRST_COMMAND, accelerator, colorref, from_colorref, menu_label};
    use crate::alert::desktop_sheet;
    use crate::menu::{AppMenus, NativeMenuItem, Row, plan};
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{ActionSheet, ColourPick, Error, Share, ShareOutcome};

    fn os(error: windows::core::Error) -> Error {
        Error::Os(error.message())
    }

    /// GPUI Kit's `hwnd_ptr`: the window's `HWND`.
    fn hwnd(window: &Window) -> Result<HWND, Error> {
        let handle = HasWindowHandle::window_handle(window).map_err(|_| Error::NoWindow)?;
        match handle.as_raw() {
            RawWindowHandle::Win32(handle) => Ok(HWND(handle.hwnd.get() as *mut _)),
            _ => Err(Error::NoWindow),
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Whether the window draws its own title bar (GPUI's `appears_transparent`): its client area then starts at
    /// the frame's top, and a menu bar in the non-client area would never show.
    pub(crate) fn custom_title_bar(window: &Window) -> bool {
        let Ok(hwnd) = hwnd(window) else {
            return false;
        };
        let mut frame = RECT::default();
        let mut client = POINT::default();
        // SAFETY: a live window of this thread; both out-pointers outlive the calls.
        unsafe {
            if GetWindowRect(hwnd, &mut frame).is_err()
                || !ClientToScreen(hwnd, &mut client).as_bool()
            {
                return false;
            }
        }
        client.y <= frame.top
    }

    /// What a menu is: the window's bar or a popup.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum MenuKind {
        Bar,
        Popup,
    }

    /// A popup's first command id: 0 is a dismissal (and every separator and disabled row).
    const POPUP_FIRST: usize = 1;

    /// A menu this code still owns: destroyed (its appended submenus with it) when dropped, unless `release`d to
    /// its new owner (a parent menu, a window, or the caller).
    struct OwnedMenu(HMENU);

    impl OwnedMenu {
        /// Hands the menu on; nothing destroys it here any more.
        fn release(self) -> HMENU {
            let menu = self.0;
            std::mem::forget(self);
            menu
        }
    }

    impl Drop for OwnedMenu {
        fn drop(&mut self) {
            // SAFETY: a menu this thread created and nobody else owns (`release` forgets the guard otherwise).
            let _ = unsafe { DestroyMenu(self.0) };
        }
    }

    /// GPUI Kit's `build_menu` and muda's `attach_item`: `rows` as a menu; a choice's command id is `first` + its
    /// command (0 without one: it cannot be chosen). On an error every menu it made is destroyed.
    ///
    /// # Safety
    /// Win32 menu calls; the caller destroys the returned menu or gives it to a window (its submenus go with it).
    unsafe fn build_menu(rows: &[Row], kind: MenuKind, first: usize) -> Result<HMENU, Error> {
        // SAFETY: as the function's.
        let created = match kind {
            MenuKind::Bar => unsafe { CreateMenu() },
            MenuKind::Popup => unsafe { CreatePopupMenu() },
        }
        .map_err(os)?;
        let menu = OwnedMenu(created);
        for row in rows {
            let grayed = |enabled: bool| match enabled {
                true => MENU_ITEM_FLAGS(0),
                false => MF_GRAYED,
            };
            let (flags, id, label, submenu) = match row {
                Row::Separator => (MF_SEPARATOR, 0, String::new(), None),
                Row::Choice {
                    title,
                    enabled,
                    checked,
                    command,
                } => {
                    let check = match checked {
                        true => MF_CHECKED,
                        false => MENU_ITEM_FLAGS(0),
                    };
                    let id = command.map_or(0, |command| first + command);
                    (
                        MF_STRING | grayed(*enabled) | check,
                        id,
                        menu_label(title),
                        None,
                    )
                }
                Row::Submenu {
                    title,
                    enabled,
                    rows,
                } => {
                    // SAFETY: as the function's; the submenu is ours until appended, then `menu`'s.
                    let submenu = OwnedMenu(unsafe { build_menu(rows, MenuKind::Popup, first) }?);
                    (
                        MF_POPUP | grayed(*enabled),
                        submenu.0.0 as usize,
                        menu_label(title),
                        Some(submenu),
                    )
                }
            };
            let label = wide(&label);
            // SAFETY: `label` outlives the call, which copies it.
            unsafe { AppendMenuW(menu.0, flags, id, PCWSTR(label.as_ptr())) }.map_err(os)?;
            // Appended: `menu` owns the submenu now and destroys it with itself.
            if let Some(submenu) = submenu {
                submenu.release();
            }
        }
        Ok(menu.release())
    }

    /// GPUI Kit's `show`: `rows` as a menu at `at` (window coordinates). `TrackPopupMenuEx` runs a modal loop, so it
    /// opens from a foreground task after the current update, never inside it; `answer` turns the chosen row's
    /// command (or `None`, dismissed) into the presentation's outcome.
    fn track_popup(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        at: Point<Pixels>,
        rows: Vec<Row>,
        answer: impl FnOnce(Option<usize>) -> Outcome + 'static,
    ) -> Result<(), Error> {
        let hwnd = hwnd(window)?;
        // `at` is logical pixels; Win32 wants physical ones.
        let scale = window.scale_factor();
        let mut point = POINT {
            x: (f32::from(at.x) * scale).round() as i32,
            y: (f32::from(at.y) * scale).round() as i32,
        };
        cx.spawn(async move |_| {
            // SAFETY: Win32 menu calls on a live window of this (the main) thread; the menu is destroyed before
            // the block ends.
            let chosen = unsafe {
                build_menu(&rows, MenuKind::Popup, POPUP_FIRST).map(|menu| {
                    let _ = ClientToScreen(hwnd, &mut point);
                    // Required so the menu dismisses when the person clicks elsewhere.
                    let _ = SetForegroundWindow(hwnd);
                    let flags = TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY;
                    let id = TrackPopupMenuEx(menu, flags.0, point.x, point.y, hwnd, None).0;
                    // TrackPopupMenu's documented fix: a message to the window so the next click is not lost.
                    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
                    let _ = DestroyMenu(menu);
                    id
                })
            };
            let outcome = match chosen {
                Ok(id) => answer(
                    usize::try_from(id)
                        .ok()
                        .and_then(|id| id.checked_sub(POPUP_FIRST)),
                ),
                Err(error) => Outcome::Failed(error),
            };
            pending::finish(token, outcome);
        })
        .detach();
        Ok(())
    }

    pub(crate) fn popup_menu(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        (at, items): (Point<Pixels>, Vec<NativeMenuItem>),
    ) -> Result<(), Error> {
        let mut ids = Vec::new();
        let rows = plan(&items, &mut ids);
        track_popup(token, window, cx, at, rows, move |command| {
            let chosen = command.and_then(|command| ids.get(command).cloned());
            Outcome::chosen(chosen.map(Answer::MenuItem))
        })
    }

    /// The action sheet as a menu at its anchor (alert.rs's `desktop_sheet`, as on macOS).
    pub(crate) fn action_sheet(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        sheet: ActionSheet,
    ) -> Result<(), Error> {
        let (at, rows, cancel) = desktop_sheet(&sheet, window.mouse_position());
        track_popup(token, window, cx, at, rows, move |command| {
            Outcome::chosen(command.or(cancel).map(Answer::Index))
        })
    }

    /// Chromium's `ColorChooserDialog::ExecuteOpen`: `ChooseColorW` on its own thread, owned by the window (as
    /// upstream GPUI's own dialogs), answered on the main thread.
    pub(crate) fn pick_colour(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        pick: ColourPick,
    ) -> Result<(), Error> {
        // The handle crosses to the dialog's thread as a number: the dialog only names it as its owner.
        let owner = hwnd(window)?.0 as isize;
        let initial = colorref(pick.initial);
        let (reply, chosen) = oneshot::channel::<Result<Option<u32>, String>>();
        std::thread::Builder::new()
            .name("system-colour".into())
            .spawn(move || {
                // Chromium keeps the 16 custom colours for the process; here they last one dialog.
                let mut custom = [COLORREF(0); 16];
                let mut dialog = CHOOSECOLORW {
                    lStructSize: size_of::<CHOOSECOLORW>() as u32,
                    hwndOwner: HWND(owner as *mut _),
                    rgbResult: COLORREF(initial),
                    lpCustColors: custom.as_mut_ptr(),
                    Flags: CC_ANYCOLOR | CC_FULLOPEN | CC_RGBINIT,
                    ..Default::default()
                };
                // SAFETY: `dialog` and `custom` outlive the modal call.
                let result = match unsafe { ChooseColorW(&mut dialog) }.as_bool() {
                    true => Ok(Some(dialog.rgbResult.0)),
                    // Cancelled, unless the dialog failed (CommDlgExtendedError names why).
                    // SAFETY: a plain query of this thread's last common dialog error.
                    false => match unsafe { CommDlgExtendedError() }.0 {
                        0 => Ok(None),
                        code => Err(format!("ChooseColorW failed: {code:#x}")),
                    },
                };
                let _ = reply.send(result);
            })
            .map_err(|error| Error::Os(error.to_string()))?;
        let initial = pick.initial;
        cx.spawn(async move |_| {
            let outcome = match chosen.await {
                Ok(Ok(Some(colour))) => {
                    Outcome::Done(Answer::Colour(from_colorref(colour, initial)))
                }
                Ok(Ok(None)) | Err(_) => Outcome::Cancelled,
                Ok(Err(error)) => Outcome::Failed(Error::Os(error)),
            };
            pending::finish(token, outcome);
        })
        .detach();
        Ok(())
    }

    /// What the share window gets, as plain values: the handler runs on whichever thread WinRT calls it on.
    struct Content {
        text: Option<String>,
        url: Option<String>,
        files: Vec<PathBuf>,
    }

    type Reply = Arc<Mutex<Option<oneshot::Sender<Result<(), String>>>>>;

    /// How a share ends once the window has the data: the app the person chose (`TargetApplicationChosen`), the
    /// window closed without one (`DataPackage::ShareCanceled`, Windows 10 2004), or nothing more to hear where
    /// Windows has no cancel event (then the data handed over is the end, as before).
    enum End {
        Chosen(String),
        Canceled,
        Unknown,
    }

    type Ended = Arc<Mutex<Option<oneshot::Sender<End>>>>;

    /// Where the keyboard focus is while the share window is up: ShareCanceled does not come on every Windows (the CI
    /// runner's Escape: none, run 47207810747), so the app's window becoming active again after the share window
    /// took the focus ends the share too, as a dismissal unless a target was chosen first.
    #[derive(Clone, Copy)]
    enum ShareFocus {
        Ours,
        Away,
    }

    fn end(ended: &Ended, how: End) {
        if let Some(ended) = ended.lock().ok().and_then(|mut ended| ended.take()) {
            let _ = ended.send(how);
        }
    }

    fn answer(reply: &Reply, result: Result<(), String>) {
        if let Some(reply) = reply.lock().ok().and_then(|mut reply| reply.take()) {
            let _ = reply.send(result);
        }
    }

    /// Chromium's `PutShareContentInEventArgs` / `PutShareContentInDataPackage`: the title (required: blank when
    /// none), text and link; files through a deferral, read on a worker thread (Chromium's async handlers).
    fn on_data_requested(
        args: Option<&DataRequestedEventArgs>,
        content: &Content,
        reply: &Reply,
        ended: &Ended,
    ) {
        let filled = (|| -> windows::core::Result<Option<(DataRequest, DataPackage, DataRequestDeferral)>> {
            let Some(args) = args else {
                return Err(windows::core::Error::empty());
            };
            let request = args.Request()?;
            let package = request.Data()?;
            package.Properties()?.SetTitle(&HSTRING::from(" "))?;
            if let Some(text) = &content.text {
                package.SetText(&HSTRING::from(text))?;
            }
            if let Some(url) = &content.url {
                package.SetWebLink(&Uri::CreateUri(&HSTRING::from(url))?)?;
            }
            let canceled = ended.clone();
            let listened = package.ShareCanceled(&TypedEventHandler::new(move |_, _| {
                end(&canceled, End::Canceled);
                Ok(())
            }));
            if listened.is_err() {
                end(ended, End::Unknown);
            }
            match content.files.is_empty() {
                true => Ok(None),
                false => {
                    let deferral = request.GetDeferral()?;
                    Ok(Some((request, package, deferral)))
                }
            }
        })();
        match filled {
            Ok(None) => answer(reply, Ok(())),
            Ok(Some((request, package, deferral))) => {
                let (files, reply) = (content.files.clone(), reply.clone());
                std::thread::spawn(move || {
                    let items = files
                        .iter()
                        .map(|path| {
                            let path = HSTRING::from(path.as_os_str());
                            StorageFile::GetFileFromPathAsync(&path)?
                                .join()?
                                .cast::<IStorageItem>()
                        })
                        .collect::<windows::core::Result<Vec<_>>>()
                        .and_then(|items| {
                            let items: Vec<Option<IStorageItem>> =
                                items.into_iter().map(Some).collect();
                            package
                                .SetStorageItems(&windows_collections::IIterable::from(items), true)
                        });
                    // A file that cannot be shared fails the whole share (the window shows why), so text and link
                    // are not shared on their own while the call answers the failure.
                    if let Err(error) = &items {
                        let _ = request.FailWithDisplayText(&HSTRING::from(error.message()));
                    }
                    let _ = deferral.Complete();
                    answer(&reply, items.map_err(|error| error.message()));
                });
            }
            Err(error) => answer(reply, Err(error.message())),
        }
    }

    /// Chromium's `ShowShareUIForWindowOperation::Run`: the data transfer manager for the window (its interop
    /// interface is cloaked: fetched as `IUnknown`, then cast), a `DataRequested` handler, the share window; no request
    /// in 30 s fails, as Chromium's `kMaxExecutionTime`. Once the window has the data, the share answers `Shared` with
    /// the app chosen (`TargetApplicationChosen`) or `Dismissed` when the window closes without one (`ShareCanceled`,
    /// or the app's window active again: `ShareFocus`); without `ShareCanceled` (before Windows 10 2004), `Shared` at
    /// once, as Chromium answers. The window opens from a foreground task: it activates and messages the app's window,
    /// which must not happen inside GPUI's update.
    pub(crate) fn share(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        share: Share,
    ) -> Result<(), Error> {
        const MAX_EXECUTION_TIME: Duration = Duration::from_secs(30);
        let hwnd = hwnd(window)?;
        let content = Content {
            text: share.text.as_ref().map(|text| text.to_string()),
            url: share.url.as_ref().map(|url| url.to_string()),
            files: share.files,
        };
        let timer = cx.background_executor().timer(MAX_EXECUTION_TIME);
        let (sender, chosen) = oneshot::channel();
        let ended: Ended = Arc::new(Mutex::new(Some(sender)));
        let focus_ended = ended.clone();
        // From the window's activation now: a window already inactive when the share opens never loses the focus to
        // it, so starting at `Ours` would never see it come back and a dismissal would hang the share.
        let started = match window.is_window_active() {
            true => ShareFocus::Ours,
            false => ShareFocus::Away,
        };
        let focus = cx.new(|_| started);
        let watch = focus.update(cx, |_, cx| {
            cx.observe_window_activation(window, move |focus, window, _| {
                // In the app's log for the check's dump: on the CI runner no share window was seen to take the focus.
                log::info!("system: share: window active {}", window.is_window_active());
                *focus = match (*focus, window.is_window_active()) {
                    (ShareFocus::Ours, false) => ShareFocus::Away,
                    (ShareFocus::Away, true) => {
                        end(&focus_ended, End::Canceled);
                        ShareFocus::Ours
                    }
                    (unchanged, _) => unchanged,
                };
            })
        });
        cx.spawn(async move |cx| {
            let (sender, shared) = oneshot::channel();
            let reply: Reply = Arc::new(Mutex::new(Some(sender)));
            let handler_reply = reply.clone();
            let (handler_ended, chosen_ended) = (ended.clone(), ended);
            let handler = TypedEventHandler::new(
                move |_, args: windows::core::Ref<DataRequestedEventArgs>| {
                    // In the app's log for the check's dump: whether the share window came up at all (CI runs
                    // 47248386393 and 47261206645 logged no activation change while it should have been up).
                    log::info!("system: share: data requested");
                    on_data_requested(args.as_ref(), &content, &handler_reply, &handler_ended);
                    // Always S_OK: a failed handler gets the process killed (Chromium); the failure is the answer.
                    Ok(())
                },
            );
            let target_chosen = TypedEventHandler::new(
                move |_, args: windows::core::Ref<TargetApplicationChosenEventArgs>| {
                    if let Some(name) = args.as_ref().and_then(|args| args.ApplicationName().ok()) {
                        end(&chosen_ended, End::Chosen(name.to_string()));
                    }
                    Ok(())
                },
            );
            let shown = (|| -> windows::core::Result<(DataTransferManager, i64, i64)> {
                let interop: IDataTransferManagerInterop =
                    windows::core::factory::<DataTransferManager, IUnknown>()?.cast()?;
                // SAFETY: a live window of this thread.
                let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd) }?;
                let registration = manager.DataRequested(&handler)?;
                let chosen_registration = manager.TargetApplicationChosen(&target_chosen)?;
                // SAFETY: a live window of this thread.
                if let Err(error) = unsafe { interop.ShowShareUIForWindow(hwnd) } {
                    let _ = manager.RemoveDataRequested(registration);
                    let _ = manager.RemoveTargetApplicationChosen(chosen_registration);
                    return Err(error);
                }
                Ok((manager, registration, chosen_registration))
            })();
            let (manager, registration, chosen_registration) = match shown {
                Ok(shown) => shown,
                Err(error) => return pending::finish(token, Outcome::Failed(os(error))),
            };
            cx.background_spawn({
                let reply = reply.clone();
                async move {
                    timer.await;
                    answer(
                        &reply,
                        Err("the share window never asked for the data".into()),
                    );
                }
            })
            .detach();
            let outcome = match shared.await {
                Ok(Ok(())) => match chosen.await {
                    Ok(how) => Outcome::Done(Answer::Share(match how {
                        End::Chosen(app) => ShareOutcome::Shared {
                            target: Some(app.into()),
                        },
                        End::Canceled => ShareOutcome::Dismissed,
                        End::Unknown => ShareOutcome::Shared { target: None },
                    })),
                    Err(_) => Outcome::Cancelled,
                },
                Ok(Err(error)) => Outcome::Failed(Error::Os(error)),
                Err(_) => Outcome::Cancelled,
            };
            let _ = manager.RemoveDataRequested(registration);
            let _ = manager.RemoveTargetApplicationChosen(chosen_registration);
            drop((watch, focus));
            pending::finish(token, outcome);
        })
        .detach();
        Ok(())
    }

    /// muda's subclass id for the menu bar (one subclass per window).
    const MENU_BAR_SUBCLASS: usize = 200;

    /// A window's menu bar: the subclass's reference data, owned by the window from `SetWindowSubclass` until
    /// `WM_NCDESTROY` (muda keeps it in its `PlatformMenu`; here the window is the only owner).
    struct MenuBar {
        /// The `AppMenus` generation the bar shows.
        generation: u64,
        menu: HMENU,
        /// Command id `FIRST_COMMAND + n` → its action.
        actions: Vec<Box<dyn Action>>,
        /// Where a chosen command goes: the window's dispatch task.
        chosen: mpsc::UnboundedSender<Box<dyn Action>>,
    }

    /// GPUI's menus as menu rows (muda's `attach_item` arguments), planned in the frame where the window knows each
    /// action's shortcut: an action row is `name\tshortcut` and its command is its index in `actions` (an enabled
    /// row only, menu.rs's `plan` rule).
    fn plan_bar(
        items: &[OwnedMenuItem],
        window: &Window,
        actions: &mut Vec<Box<dyn Action>>,
    ) -> Vec<Row> {
        items
            .iter()
            .filter_map(|item| match item {
                OwnedMenuItem::Separator => Some(Row::Separator),
                OwnedMenuItem::Submenu(menu) => Some(Row::Submenu {
                    title: menu.name.clone(),
                    enabled: !menu.disabled,
                    rows: plan_bar(&menu.items, window, actions),
                }),
                // macOS's Services menu: Windows has none.
                OwnedMenuItem::SystemMenu(_) => None,
                OwnedMenuItem::Action {
                    name,
                    action,
                    checked,
                    disabled,
                    ..
                } => {
                    let shortcut = window
                        .highest_precedence_binding_for_action(action.as_ref())
                        .filter(|binding| binding.keystrokes().len() == 1)
                        .and_then(|binding| {
                            binding.keystrokes().first().map(|keystroke| {
                                accelerator(keystroke.modifiers(), keystroke.key())
                            })
                        });
                    let enabled = !disabled;
                    Some(Row::Choice {
                        title: match shortcut {
                            Some(shortcut) => format!("{name}\t{shortcut}").into(),
                            None => name.clone().into(),
                        },
                        enabled,
                        checked: *checked,
                        command: enabled.then(|| {
                            actions.push(action.boxed_clone());
                            actions.len() - 1
                        }),
                    })
                }
            })
            .collect()
    }

    /// The window's bar, when its subclass is on.
    fn attached(hwnd: HWND) -> Option<*mut MenuBar> {
        let mut data = 0usize;
        // SAFETY: a live window of this thread; `data` outlives the call. It sends no message.
        let on = unsafe {
            GetWindowSubclass(
                hwnd,
                Some(menu_bar_proc),
                MENU_BAR_SUBCLASS,
                Some(&mut data),
            )
        };
        on.as_bool().then_some(data as *mut MenuBar)
    }

    /// muda's `init_for_hwnd`: puts the app's menus ([`AppMenus`]) on the window as its menu bar, once per
    /// generation (the bar is rebuilt when they change); a chosen row dispatches its action to the window, as GPUI's
    /// macOS menu bar does. Called in the frame, it only plans: `SetMenu` resizes the window, whose messages must
    /// reach GPUI outside its update, so the bar goes on from a foreground task.
    pub(crate) fn menu_bar(window: &mut Window, cx: &mut App) -> Result<(), Error> {
        let planned = hwnd(window)?;
        let Some(AppMenus { menus, generation }) = cx.try_global::<AppMenus>() else {
            return Ok(());
        };
        let generation = *generation;
        // SAFETY: the subclass's data is the `MenuBar` `put` boxed, alive until `WM_NCDESTROY`, on this thread.
        let current = attached(planned).map(|bar| unsafe { (*bar).generation });
        if current == Some(generation) {
            return Ok(());
        }
        let mut actions = Vec::new();
        let rows: Vec<Row> = menus
            .iter()
            .map(|menu| Row::Submenu {
                title: menu.name.clone(),
                enabled: !menu.disabled,
                rows: plan_bar(&menu.items, window, &mut actions),
            })
            .collect();
        let handle = Window::window_handle(window);
        cx.spawn(async move |cx| {
            // The window may have closed since this task was planned: resolve its HWND again
            // through the handle (as macOS does) and bail rather than touch a stale HWND.
            let resolved = handle.update(cx, |_, window, _| hwnd(window));
            let Ok(Ok(hwnd)) = resolved else {
                return;
            };
            // A frame since may have put this generation on already.
            // SAFETY: as above.
            let current = attached(hwnd).map(|bar| unsafe { (*bar).generation });
            if current == Some(generation) {
                return;
            }
            // SAFETY: Win32 menu calls on a live window of this thread, outside GPUI's update.
            let menu = match unsafe { build_menu(&rows, MenuKind::Bar, FIRST_COMMAND) } {
                Ok(menu) => menu,
                Err(error) => return log::error!("system: the Windows menu bar: {error}"),
            };
            match attached(hwnd) {
                // SAFETY: as above; the old menu is destroyed once replaced.
                Some(bar) => unsafe {
                    let old = std::mem::replace(&mut (*bar).menu, menu);
                    (*bar).generation = generation;
                    (*bar).actions = actions;
                    let _ = SetMenu(hwnd, Some(menu));
                    let _ = DestroyMenu(old);
                },
                None => {
                    let (chosen, mut commands) = mpsc::unbounded::<Box<dyn Action>>();
                    let bar = Box::into_raw(Box::new(MenuBar {
                        generation,
                        menu,
                        actions,
                        chosen,
                    }));
                    // SAFETY: the boxed bar goes to the subclass, which frees it at `WM_NCDESTROY`.
                    unsafe {
                        if !SetWindowSubclass(
                            hwnd,
                            Some(menu_bar_proc),
                            MENU_BAR_SUBCLASS,
                            bar as usize,
                        )
                        .as_bool()
                        {
                            drop(Box::from_raw(bar));
                            let _ = DestroyMenu(menu);
                            return log::error!(
                                "system: the Windows menu bar: SetWindowSubclass failed"
                            );
                        }
                        let _ = SetMenu(hwnd, Some(menu));
                    }
                    // Ends when the window's bar is freed (`WM_NCDESTROY` drops the sender).
                    cx.spawn(async move |cx| {
                        while let Ok(action) = commands.recv().await {
                            let _ = handle
                                .update(cx, |_, window, cx| window.dispatch_action(action, cx));
                        }
                    })
                    .detach();
                }
            }
            // SAFETY: a live window of this thread.
            let _ = unsafe { DrawMenuBar(hwnd) };
        })
        .detach();
        Ok(())
    }

    /// muda's `menu_subclass_proc`: a `WM_COMMAND` from the bar (high word 0, no control) sends its action; the
    /// window's end frees the bar.
    ///
    /// # Safety
    /// Windows calls it, on the window's thread, only for a window `menu_bar` subclassed: `data` is then that
    /// window's boxed `MenuBar`, alive until `WM_NCDESTROY` frees it here.
    unsafe extern "system" fn menu_bar_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        subclass: usize,
        data: usize,
    ) -> LRESULT {
        match message {
            WM_COMMAND if (wparam.0 >> 16) & 0xffff == 0 && lparam.0 == 0 => {
                // SAFETY: `data` is this subclass's live `MenuBar` (see `menu_bar`); messages arrive on its thread.
                let bar = unsafe { &*(data as *const MenuBar) };
                match (wparam.0 & 0xffff)
                    .checked_sub(FIRST_COMMAND)
                    .and_then(|n| bar.actions.get(n))
                {
                    Some(action) => {
                        let _ = bar.chosen.unbounded_send(action.boxed_clone());
                        LRESULT(0)
                    }
                    // SAFETY: passes the message on unchanged.
                    None => unsafe { DefSubclassProc(hwnd, message, wparam, lparam) },
                }
            }
            WM_NCDESTROY => {
                // SAFETY: the subclass ends here and owned the box (see `menu_bar`); the window destroys its menu.
                unsafe {
                    let _ = RemoveWindowSubclass(hwnd, Some(menu_bar_proc), subclass);
                    drop(Box::from_raw(data as *mut MenuBar));
                    DefSubclassProc(hwnd, message, wparam, lparam)
                }
            }
            // SAFETY: passes the message on unchanged.
            _ => unsafe { DefSubclassProc(hwnd, message, wparam, lparam) },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_rows() {
        let m = |control, shift, alt, platform| Modifiers {
            control,
            shift,
            alt,
            platform,
            function: false,
        };
        // (name, modifiers, GPUI key, menu text): muda's modifier order and key labels.
        let rows = [
            (
                "a letter uppercased",
                m(true, false, false, false),
                "s",
                "Ctrl+S",
            ),
            (
                "modifiers in muda's order",
                m(true, true, true, true),
                "n",
                "Ctrl+Shift+Alt+Win+N",
            ),
            (
                "a named key",
                m(false, false, true, false),
                "pagedown",
                "Alt+PgDn",
            ),
            ("escape", m(false, false, false, false), "escape", "Esc"),
            (
                "a function key",
                m(false, true, false, false),
                "f5",
                "Shift+F5",
            ),
            ("delete", m(true, false, false, false), "delete", "Ctrl+Del"),
            ("space", m(true, false, false, false), "space", "Ctrl+Space"),
            ("a symbol", m(true, false, false, false), "=", "Ctrl+="),
        ];
        for (name, modifiers, key, want) in rows {
            assert_eq!(accelerator(&modifiers, key), want, "{name}");
        }
    }

    #[test]
    fn colorref_rows() {
        let rgb = |hex: u32, a: f32| {
            Hsla::from(parallax::gpui::Rgba {
                a,
                ..parallax::gpui::rgb(hex)
            })
        };
        // (name, colour, COLORREF): 0x00BBGGRR, the alpha dropped going in and kept (8-bit) coming back.
        let rows = [
            ("red", rgb(0xff0000, 1.), 0x0000ff),
            ("blue", rgb(0x0000ff, 1.), 0xff0000),
            ("the example's blue", rgb(0x3b82f6, 1.), 0xf6823b),
            ("translucent: alpha dropped", rgb(0x00ff00, 0.5), 0x00ff00),
        ];
        for (name, colour, want) in rows {
            assert_eq!(colorref(colour), want, "{name}");
            let back = from_colorref(want, colour);
            assert_eq!(colorref(back), want, "{name}: back from the COLORREF");
            assert_eq!(
                color8::to_rgba8(back)[3],
                color8::to_rgba8(colour)[3],
                "{name}: alpha kept"
            );
        }
    }

    #[test]
    fn menu_label_rows() {
        // (label, what Win32 is given): `&` would underline the next letter.
        let rows = [
            ("Save", "Save"),
            ("Fish & Chips", "Fish && Chips"),
            ("&&", "&&&&"),
        ];
        for (label, want) in rows {
            assert_eq!(menu_label(label), want, "{label}");
        }
    }
}
