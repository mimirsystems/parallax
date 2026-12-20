//! iOS: the plugin's Swift, Objective-C and Objective-C++ (ios/, `[package.metadata.parallax.ios]`), linked into
//! the app by cargo-parallax. Rust calls their presenters with GPUI's `UIView` and the presentation's token; each
//! answers once through one of the `parallax_system_answer_*` functions here (ios/ParallaxSystem.h), on the
//! main thread GPUI runs on.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;

use parallax::gpui::{
    AnyElement, AnyWindowHandle, App, AsyncApp, Bounds, Hitbox, HitboxBehavior, Pixels, Point,
    Rgba, SharedString, Window, canvas, div, point, prelude::*, px,
};
use parallax::widgets::jiff::civil::DateTime;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::alert::{ActionSheet, ButtonRole};
use crate::colour::from_components;
use crate::date::{DateMode, DatePick};
use crate::files::{FileSource, ImageKinds, ImagePick, PickedFile};
use crate::menu::{Grouping, MenuItemId, NativeMenuItem, OnSelect, Rows, rn_menu_actions};
use crate::pending::{self, Answer, Outcome, Token};
use crate::{ColourPick, Error, NativeContextMenu, Share, ShareOutcome};

/// UIKit's `CGRect` (four `CGFloat`s, doubles on 64-bit iOS): where a popover points.
#[repr(C)]
#[derive(Clone, Copy)]
struct CgRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// A popover's anchor; an empty rectangle centres it with no arrow (ParallaxPresent.m).
fn anchor(bounds: Option<Bounds<Pixels>>) -> CgRect {
    let bounds = bounds.unwrap_or_default();
    CgRect {
        x: f64::from(f32::from(bounds.origin.x)),
        y: f64::from(f32::from(bounds.origin.y)),
        width: f64::from(f32::from(bounds.size.width)),
        height: f64::from(f32::from(bounds.size.height)),
    }
}

/// A civil date-time for ios/RNDateTimePicker.m: a Gregorian date and time of day in the person's time zone.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Civil {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
}

impl From<DateTime> for Civil {
    fn from(at: DateTime) -> Self {
        Self {
            year: at.year().into(),
            month: at.month().into(),
            day: at.day().into(),
            hour: at.hour().into(),
            minute: at.minute().into(),
            second: at.second().into(),
        }
    }
}

// The ios/ presenters (ParallaxSystem.h). Their contract: called on the main thread with GPUI's live UIView;
// strings are NUL-terminated UTF-8 and arrays hold `count` entries, all only borrowed for the call (copied before it
// returns); each presentation that returns true (or that answered already) answers its token exactly once.
unsafe extern "C" {
    // ios/ParallaxMenu.swift
    fn parallax_system_popup_menu(
        token: u64,
        view: *mut c_void,
        x: f64,
        y: f64,
        json: *const c_char,
    );
    // ios/RCTActionSheetManager.mm
    fn parallax_system_action_sheet(
        token: u64,
        view: *mut c_void,
        title: *const c_char,
        message: *const c_char,
        labels: *const *const c_char,
        roles: *const u8,
        count: usize,
        anchor: CgRect,
    ) -> bool;
    fn parallax_system_share(
        token: u64,
        view: *mut c_void,
        message: *const c_char,
        url: *const c_char,
        files: *const *const c_char,
        count: usize,
        anchor: CgRect,
    ) -> bool;
    // ios/RNDateTimePicker.m
    fn parallax_system_pick_date(
        token: u64,
        view: *mut c_void,
        mode: u8,
        initial: Civil,
        has_min: bool,
        min: Civil,
        has_max: bool,
        max: Civil,
        minute_interval: i64,
        anchor: CgRect,
    ) -> bool;
    // ios/ImagePickerManager.mm
    fn parallax_system_pick_images(
        token: u64,
        view: *mut c_void,
        kind: u8,
        limit: i64,
        anchor: CgRect,
    ) -> bool;
    // ios/ParallaxColourPicker.m
    fn parallax_system_pick_colour(
        token: u64,
        view: *mut c_void,
        red: f64,
        green: f64,
        blue: f64,
        alpha: f64,
        supports_alpha: bool,
        anchor: CgRect,
    ) -> bool;
    fn parallax_system_context_menu_install(view: *mut c_void);
    // ios/ParallaxPresent.m
    fn parallax_system_has_menu_bar() -> bool;
}

/// The `AppMenus` route's probe: UIKit shows the main menu as a bar only on an iPad.
pub(crate) fn has_menu_bar() -> bool {
    // SAFETY: a plain query of UIDevice, no arguments; the route is asked on the main thread.
    unsafe { parallax_system_has_menu_bar() }
}

/// GPUI's `UIView` for `window`: what every presentation hangs off.
fn ui_view(window: &Window) -> Result<*mut c_void, Error> {
    let handle = HasWindowHandle::window_handle(window).map_err(|_| Error::NoWindow)?;
    match handle.as_raw() {
        RawWindowHandle::UiKit(handle) => Ok(handle.ui_view.as_ptr()),
        _ => Err(Error::NoWindow),
    }
}

fn c_string(text: &str) -> Result<CString, Error> {
    CString::new(text).map_err(|e| Error::Invalid {
        reason: format!("text with a NUL byte: {e}"),
    })
}

fn optional(text: Option<&str>) -> Result<Option<CString>, Error> {
    text.map(c_string).transpose()
}

fn ptr(text: &Option<CString>) -> *const c_char {
    text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr())
}

/// A presenter's refusal: no window to present in, or UIKit refused (another presentation is still presenting or
/// dismissing).
fn shown(presented: bool) -> Result<(), Error> {
    match presented {
        true => Ok(()),
        false => Err(Error::Os(
            "UIKit did not present it: no window, or another presentation is still on screen"
                .into(),
        )),
    }
}

/// `popup_menu`'s native arm: UIEditMenuInteraction at `position` (ParallaxMenu.swift).
pub(crate) fn popup_menu(
    token: Token,
    window: &mut Window,
    _: &mut App,
    (position, items): (Point<Pixels>, Vec<NativeMenuItem>),
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let json = c_string(&rn_menu_actions(&items, Grouping::InlineGroups).to_string())?;
    // SAFETY: the block's contract; `json` lives until the call returns.
    unsafe {
        parallax_system_popup_menu(
            token.raw(),
            view,
            f64::from(f32::from(position.x)),
            f64::from(f32::from(position.y)),
            json.as_ptr(),
        )
    };
    Ok(())
}

/// An element's context menu as last painted: what UIKit's context menu interaction on GPUI's view asks about.
#[derive(Clone)]
struct Region {
    /// GPUI's `UIView`, as an address: the interaction asks with its own view.
    view: usize,
    window: AnyWindowHandle,
    id: SharedString,
    hitbox: Hitbox,
    items: Rows,
    on_select: OnSelect,
    cx: AsyncApp,
}

/// Every window's context menu regions, and the one whose menu UIKit last opened (its choice arrives after the menu
/// closed, when a new paint may have replaced the region).
#[derive(Default)]
struct ContextMenus {
    regions: Vec<Region>,
    open: Option<Region>,
}

thread_local! {
    /// A thread-local because the OS forces it: UIKit's interaction asks through Objective-C callbacks with no GPUI
    /// context, on the main thread GPUI runs on (as pending.rs's slot).
    static CONTEXT_MENUS: RefCell<ContextMenus> = RefCell::default();
}

/// `.native_context_menu` on iOS: each paint records the element's region for UIKit's context menu interaction
/// (installed on GPUI's view once), which opens it on UIKit's own long press or secondary click, with its lifted
/// preview. A region keeps its place by window and id; later regions are painted later, so the last one under the
/// press is the innermost.
pub(crate) fn context_menu(menu: NativeContextMenu) -> AnyElement {
    let NativeContextMenu {
        id,
        child,
        items,
        on_select,
        ..
    } = menu;
    let region_id = id.clone();
    div()
        .id(id)
        .relative()
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, cx| {
                    let Ok(view) = ui_view(window) else {
                        return;
                    };
                    let region = Region {
                        view: view as usize,
                        window: Window::window_handle(window),
                        id: region_id,
                        hitbox,
                        items,
                        on_select,
                        cx: cx.to_async(),
                    };
                    CONTEXT_MENUS.with_borrow_mut(|menus| {
                        menus
                            .regions
                            .retain(|old| !(old.window == region.window && old.id == region.id));
                        menus.regions.push(region);
                    });
                    // SAFETY: GPUI's live view, on the main thread; the call adds the interaction only once.
                    unsafe { parallax_system_context_menu_install(view) };
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(child)
        .into_any_element()
}

/// The interaction's question: is a context menu's region under (x, y) in `view`? Writes its bounds (the lifted
/// preview's shape) and keeps it as the open one. Regions of closed windows are dropped on the way.
///
/// # Safety
/// `bounds` points at a writable `CGRect` (ParallaxMenu.swift's call).
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_system_context_menu_at(
    view: *mut c_void,
    x: f64,
    y: f64,
    bounds: *mut CgRect,
) -> bool {
    let at = point(px(x as f32), px(y as f32));
    let regions = CONTEXT_MENUS.with_borrow(|menus| menus.regions.clone());
    let mut closed = Vec::new();
    let found = regions
        .iter()
        .rev()
        .filter(|region| region.view == view as usize)
        .find(|region| {
            let mut cx = region.cx.clone();
            let hovered = region.window.update(&mut cx, |_, window, _| {
                region.hitbox.is_hovered_at(at, window)
            });
            hovered.unwrap_or_else(|_| {
                closed.push(region.window);
                false
            })
        })
        .cloned();
    CONTEXT_MENUS.with_borrow_mut(|menus| {
        menus
            .regions
            .retain(|region| !closed.contains(&region.window));
        menus.open = found.clone();
    });
    let Some(region) = found else {
        return false;
    };
    // SAFETY: the function's contract.
    unsafe { *bounds = anchor(Some(region.hitbox.bounds)) };
    true
}

/// The open menu's rows as react-native-menu's actions (JSON), built now; null when none is open or its window
/// closed. The caller frees it with `parallax_system_free_string`.
#[unsafe(no_mangle)]
extern "C" fn parallax_system_context_menu_rows() -> *mut c_char {
    let Some(region) = CONTEXT_MENUS.with_borrow(|menus| menus.open.clone()) else {
        return std::ptr::null_mut();
    };
    let mut cx = region.cx.clone();
    let rows = region
        .window
        .update(&mut cx, |_, window, cx| (region.items)(window, cx));
    let json = rows.map(|rows| rn_menu_actions(&rows, Grouping::InlineGroups).to_string());
    match json.ok().and_then(|json| CString::new(json).ok()) {
        Some(json) => json.into_raw(),
        None => std::ptr::null_mut(),
    }
}

/// The open menu's choice: its `on_select` gets the id.
///
/// # Safety
/// `id` is a NUL-terminated string that lives for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_system_context_menu_chosen(id: *const c_char) {
    // SAFETY: the function's contract.
    let Some(id) = (unsafe { text(id) }) else {
        return;
    };
    let Some(region) = CONTEXT_MENUS.with_borrow(|menus| menus.open.clone()) else {
        return;
    };
    let mut cx = region.cx.clone();
    let _ = region.window.update(&mut cx, |_, window, cx| {
        (region.on_select)(&MenuItemId::from(id), window, cx)
    });
}

/// Frees a string Rust handed to Swift.
///
/// # Safety
/// `text` came from `CString::into_raw` here and is freed once.
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_system_free_string(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: the function's contract.
        drop(unsafe { CString::from_raw(text) });
    }
}

/// `action_sheet`'s native arm: UIAlertController's action sheet (RCTActionSheetManager.mm). Each role is
/// `ParallaxButtonRole` there, which takes the first cancel as React Native's `cancelButtonIndex` and every
/// destructive one into `destructiveButtonIndices`.
pub(crate) fn action_sheet(
    token: Token,
    window: &mut Window,
    _: &mut App,
    sheet: ActionSheet,
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let title = optional(sheet.title.as_deref())?;
    let message = optional(sheet.message.as_deref())?;
    let labels = sheet
        .actions
        .iter()
        .map(|action| c_string(&action.label))
        .collect::<Result<Vec<_>, _>>()?;
    let label_ptrs: Vec<*const c_char> = labels.iter().map(|label| label.as_ptr()).collect();
    let roles: Vec<u8> = sheet
        .actions
        .iter()
        .map(|action| match action.role {
            ButtonRole::Default => 0,
            ButtonRole::Cancel => 1,
            ButtonRole::Destructive => 2,
        })
        .collect();
    // SAFETY: the block's contract; every pointer lives until the call returns, `count` is both arrays' length.
    shown(unsafe {
        parallax_system_action_sheet(
            token.raw(),
            view,
            ptr(&title),
            ptr(&message),
            label_ptrs.as_ptr(),
            roles.as_ptr(),
            roles.len(),
            anchor(Some(sheet.anchor)),
        )
    })
}

/// `share`'s native arm: UIActivityViewController (RCTActionSheetManager.mm).
pub(crate) fn share(
    token: Token,
    window: &mut Window,
    _: &mut App,
    share: Share,
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let message = optional(share.text.as_deref())?;
    let url = optional(share.url.as_deref())?;
    let files = share
        .files
        .iter()
        .map(|path| c_string(&path.to_string_lossy()))
        .collect::<Result<Vec<_>, _>>()?;
    let file_ptrs: Vec<*const c_char> = files.iter().map(|file| file.as_ptr()).collect();
    // SAFETY: as `action_sheet`.
    shown(unsafe {
        parallax_system_share(
            token.raw(),
            view,
            ptr(&message),
            ptr(&url),
            file_ptrs.as_ptr(),
            file_ptrs.len(),
            anchor(share.anchor),
        )
    })
}

/// `pick_date`'s native arm: UIDatePicker in a sheet, or a popover on an iPad (RNDateTimePicker.m). The mode is
/// a row of `ParallaxDateModes` there.
pub(crate) fn pick_date(
    token: Token,
    window: &mut Window,
    _: &mut App,
    pick: DatePick,
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let mode = match pick.mode {
        DateMode::Date => 0,
        DateMode::Time => 1,
        DateMode::DateTime => 2,
    };
    // SAFETY: the block's contract; plain values only.
    shown(unsafe {
        parallax_system_pick_date(
            token.raw(),
            view,
            mode,
            pick.initial.into(),
            pick.min.is_some(),
            pick.min.map(Civil::from).unwrap_or_default(),
            pick.max.is_some(),
            pick.max.map(Civil::from).unwrap_or_default(),
            pick.minute_interval.into(),
            anchor(pick.anchor),
        )
    })
}

/// `pick_images`' native arm: PHPickerViewController (ImagePickerManager.mm). The kind is a row of
/// `ParallaxMediaTypes` there (react-native-image-picker's `mediaType`); PHPicker's limit 0 is "no limit".
pub(crate) fn pick_images(
    token: Token,
    window: &mut Window,
    _: &mut App,
    pick: ImagePick,
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let limit = pick
        .limit
        .map_or(0, |limit| i64::try_from(limit.max(1)).unwrap_or(i64::MAX));
    let kind = match pick.kinds {
        ImageKinds::Images => 0,
        ImageKinds::Videos => 1,
        ImageKinds::Both => 2,
    };
    // SAFETY: the block's contract; plain values only.
    shown(unsafe { parallax_system_pick_images(token.raw(), view, kind, limit, anchor(None)) })
}

/// `pick_colour`'s native arm: UIColorPickerViewController (ParallaxColourPicker.m).
pub(crate) fn pick_colour(
    token: Token,
    window: &mut Window,
    _: &mut App,
    pick: ColourPick,
) -> Result<(), Error> {
    let view = ui_view(window)?;
    let rgba = Rgba::from(pick.initial);
    // SAFETY: the block's contract; plain values only.
    shown(unsafe {
        parallax_system_pick_colour(
            token.raw(),
            view,
            rgba.r.into(),
            rgba.g.into(),
            rgba.b.into(),
            rgba.a.into(),
            pick.alpha,
            anchor(None),
        )
    })
}

/// A C string from Objective-C or Swift as text; `None` for null.
///
/// # Safety
/// `ptr` is null, or a NUL-terminated string that lives for the call.
unsafe fn text(ptr: *const c_char) -> Option<String> {
    match ptr.is_null() {
        true => None,
        // SAFETY: the function's contract.
        false => Some(
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned(),
        ),
    }
}

/// An action sheet's chosen index; -1 when it was dismissed.
#[unsafe(no_mangle)]
extern "C" fn parallax_system_answer_index(token: u64, index: i64) {
    let index = usize::try_from(index).ok().map(Answer::Index);
    pending::finish(Token::from_raw(token), Outcome::chosen(index));
}

/// A popup menu's chosen action id; null when it was dismissed.
///
/// # Safety
/// `id` is null or a NUL-terminated string that lives for the call (ParallaxSystem.h's contract).
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_system_answer_menu(token: u64, id: *const c_char) {
    // SAFETY: the function's contract.
    let id = unsafe { text(id) }.map(|id| Answer::MenuItem(MenuItemId::from(id)));
    pending::finish(Token::from_raw(token), Outcome::chosen(id));
}

/// The share sheet's end: completed with the activity type, or closed without sharing.
///
/// # Safety
/// `activity` is null or a NUL-terminated string that lives for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_system_answer_shared(
    token: u64,
    completed: bool,
    activity: *const c_char,
) {
    let outcome = match completed {
        true => ShareOutcome::Shared {
            // SAFETY: the function's contract.
            target: unsafe { text(activity) }.map(Into::into),
        },
        false => ShareOutcome::Dismissed,
    };
    pending::finish(
        Token::from_raw(token),
        Outcome::Done(Answer::Share(outcome)),
    );
}

/// The date picker's answer, a Gregorian date and time; `picked` false when it was cancelled.
#[unsafe(no_mangle)]
extern "C" fn parallax_system_answer_date(
    token: u64,
    picked: bool,
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
) {
    let at = Civil {
        year,
        month,
        day,
        hour,
        minute,
        second,
    };
    let outcome = match picked {
        false => Outcome::Cancelled,
        true => match civil(at) {
            Some(at) => Outcome::Done(Answer::Date(at)),
            None => Outcome::Failed(Error::Os(format!(
                "the picker answered no valid date: {year}-{month}-{day} {hour}:{minute}:{second}"
            ))),
        },
    };
    pending::finish(Token::from_raw(token), outcome);
}

fn civil(at: Civil) -> Option<DateTime> {
    DateTime::new(
        at.year.try_into().ok()?,
        at.month.try_into().ok()?,
        at.day.try_into().ok()?,
        at.hour.try_into().ok()?,
        at.minute.try_into().ok()?,
        at.second.try_into().ok()?,
        0,
    )
    .ok()
}

/// The photo picker's copies (paths under tmp, names, MIME types or null); none when it was dismissed.
///
/// # Safety
/// With `count` above 0, `paths`, `names` and `mimes` each point at `count` entries, each null or a NUL-terminated
/// string, all living for the call (ImagePickerManager.mm's answer).
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_system_answer_files(
    token: u64,
    count: usize,
    paths: *const *const c_char,
    names: *const *const c_char,
    mimes: *const *const c_char,
) {
    let files = (0..count)
        .filter_map(|i| {
            // SAFETY: the function's contract: `i < count` entries of three live arrays, each entry a C string.
            let (path, name, mime) = unsafe {
                (
                    text(*paths.add(i)),
                    text(*names.add(i)),
                    text(*mimes.add(i)),
                )
            };
            Some(PickedFile {
                name: name.unwrap_or_default(),
                mime,
                source: FileSource::Path(PathBuf::from(path?)),
            })
        })
        .collect();
    pending::finish(Token::from_raw(token), Outcome::Done(Answer::Files(files)));
}

/// The colour picker's colour (sRGB components), rounded to 8 bits as every target answers.
#[unsafe(no_mangle)]
extern "C" fn parallax_system_answer_colour(
    token: u64,
    picked: bool,
    red: f64,
    green: f64,
    blue: f64,
    alpha: f64,
) {
    let colour = picked.then(|| Answer::Colour(from_components(red, green, blue, alpha)));
    pending::finish(Token::from_raw(token), Outcome::chosen(colour));
}

/// A presentation that failed after it began.
///
/// # Safety
/// `reason` is null or a NUL-terminated string that lives for the call.
#[unsafe(no_mangle)]
unsafe extern "C" fn parallax_system_answer_failed(token: u64, reason: *const c_char) {
    // SAFETY: the function's contract.
    let reason = unsafe { text(reason) }.unwrap_or_default();
    pending::finish(Token::from_raw(token), Outcome::Failed(Error::Os(reason)));
}
