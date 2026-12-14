//! `web_session` and `web_view` on WebView2's visual hosting (docs/inlay-windows.md): the session owns the page, the
//! view the DirectComposition visual on GPUI's own device it renders into, so there is no child window. WebView2 takes
//! no mouse input of its own there: the view sends it on.

mod screencast;
mod session;

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

use ::windows::Win32::Foundation::{HWND, RECT};
use parallax::gpui::{
    App, BackgroundExecutor, Edges, Modifiers, MouseButton, NativeViewFocusAnswer,
    NativeViewFocusEntry, NativeViewTabStops, NavigationDirection, Pixels, PlatformInput, Point,
    ScrollDelta, ScrollTowards, Size, SvgRenderer, Window,
};
use parallax_inlay::WireReader;
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, TakePictureForGlass, windows,
};
use webview2_com::Microsoft::Web::WebView2::Win32::*;

use crate::WebViewProps;
use session::Session;

pub fn web_session(
    event_sender: InlayEventSender,
    window: &mut Window,
    _: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let hwnd = windows::hwnd("web_session", window)?;
    Ok(Session::new(event_sender, hwnd))
}

pub fn web_view(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let readers = (cx.background_executor().clone(), cx.svg_renderer());
    let shown = windows::View::new("web_view", &event_sender, window)?;
    let hwnd = windows::hwnd("web_view", window)?;
    Ok(Rc::new_cyclic(|this| View {
        this: this.clone(),
        event_sender,
        hwnd,
        shown,
        props: RefCell::default(),
        session: RefCell::default(),
        place: Cell::default(),
        visible: Cell::new(true),
        changed: OnceCell::new(),
        readers,
    }))
}

/// Where a session's page shows.
struct View {
    this: Weak<View>,
    event_sender: InlayEventSender,
    hwnd: HWND,
    /// WebView2 renders the page into its visual.
    shown: windows::View,
    props: RefCell<WebViewProps>,
    session: RefCell<Option<Rc<Session>>>,
    place: Cell<Place>,
    visible: Cell<bool>,
    /// For the glass over it, once the view is in a window.
    changed: OnceCell<PictureForGlassChanged>,
    /// What the page's pictures are decoded with.
    readers: (BackgroundExecutor, SvgRenderer),
}

#[derive(Clone, Copy, Default)]
struct Place {
    origin: Point<Pixels>,
    size: Size<Pixels>,
    scale: f32,
}

impl View {
    /// Device px in the window. WebView2 renders at its visual's origin (GPUI places the visual), but places its popups
    /// (a `<select>`'s list, the context menu, the IME's candidates) from these bounds, as Microsoft's WinComp sample
    /// sets them.
    fn bounds(&self) -> RECT {
        let Place {
            origin,
            size,
            scale,
        } = self.place.get();
        let px = |length: Pixels| (f32::from(length) * scale).round() as i32;
        RECT {
            left: px(origin.x),
            top: px(origin.y),
            right: px(origin.x + size.width),
            bottom: px(origin.y + size.height),
        }
    }

    fn insets(&self) -> Edges<f64> {
        self.props.borrow().content_insets
    }

    fn transparent(&self) -> bool {
        self.props.borrow().transparent_background
    }

    /// The page shows something else.
    fn changed(&self) {
        if let Some(changed) = self.changed.get() {
            changed.send();
        }
    }

    fn with_session(&self, tell: impl FnOnce(&Session)) {
        let session = self.session.borrow().clone();
        if let Some(session) = session {
            tell(&session);
        }
    }

    fn placed(&self, change: impl FnOnce(&mut Place)) {
        let mut place = self.place.get();
        change(&mut place);
        self.place.set(place);
        self.with_session(|session| session.place(self));
    }

    /// WebView2's positions are device px from the page's top left.
    fn at(&self, position: Point<Pixels>) -> [i32; 2] {
        let scale = self.place.get().scale;
        [position.x, position.y].map(|logical| (f32::from(logical) * scale).round() as i32)
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        self.shown.pointer()
    }

    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        self.changed.set(changed).ok();
        let this = self.this.clone();
        Some(Box::new(move |wanted| {
            let this = this.clone();
            Box::pin(async move {
                let (screencast, (background, svg_renderer)) = {
                    let view = this.upgrade()?;
                    let session = view.session.borrow().clone()?;
                    let screencast = session.screencast.borrow().clone();
                    (
                        screencast.filter(|_| session.shows(&view))?,
                        view.readers.clone(),
                    )
                };
                screencast.take(wanted, background, svg_renderer).await
            })
        }))
    }

    fn apply_props(
        &self,
        mask: u64,
        from: &mut WireReader,
        live_inlays: &LiveInlays,
    ) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        if mask & WebViewProps::SESSION != 0 {
            let next = live_inlays.get::<Session>(self.props.borrow().session);
            let past = self.session.replace(next);
            if let Some(past) = past {
                past.leave(self);
            }
            self.with_session(|session| session.show(self));
        } else {
            self.with_session(|session| session.dress(self));
        }
        Some(())
    }

    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        // A hidden page stops painting and its timers slow down.
        self.visible.set(proximity != ScreenProximity::Far);
        self.with_session(|session| session.reveal(self));
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        self.placed(|place| {
            place.size = size;
            place.scale = scale;
        });
    }

    fn view_moved(&self, origin: Point<Pixels>, scale: f32) {
        self.placed(|place| {
            place.origin = origin;
            place.scale = scale;
        });
    }

    /// GPUI gives the page the keyboard with this, however the focus came to it, and its window takes it back.
    fn tab_stops(&self) -> NativeViewTabStops {
        let this = self.this.clone();
        NativeViewTabStops::PartsAreTabStops(Rc::new(move |entry, _, _| {
            let reason = match entry {
                NativeViewFocusEntry::AtPartFocusedBefore => {
                    COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC
                }
                NativeViewFocusEntry::AtFirstPart => COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT,
                NativeViewFocusEntry::AtLastPart => COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS,
            };
            let took = this.upgrade().and_then(|view| {
                let session = view.session.borrow().clone()?;
                Some(session.focus(&view, reason))
            });
            took.unwrap_or(NativeViewFocusAnswer::NothingToFocus)
        }))
    }

    fn can_scroll_towards(&self, towards: ScrollTowards) -> bool {
        let session = self.session.borrow();
        session
            .as_ref()
            .is_some_and(|session| session.scrollable.contains(towards))
    }

    /// Keys never come here while the page has them: WebView2 takes the window's keyboard focus and reads them itself.
    fn handle_input(&self, input: &PlatformInput) -> bool {
        let Some(session) = self.session.borrow().clone() else {
            return false;
        };
        let send = |kind, keys, data: i32, position| {
            session.mouse(kind, keys, data as u32, self.at(position));
        };
        match input {
            PlatformInput::MouseDown(event) => {
                let Some(button) = Button::of(event.button) else {
                    return false;
                };
                // Windows sends every second press of a run as a double click.
                let kind = match event.click_count % 2 {
                    0 => button.double,
                    _ => button.down,
                };
                let keys = virtual_keys(event.modifiers, Some(event.button));
                send(kind, keys, button.data, event.position);
                // Also when it is GPUI's focused view already: the window may have been left and come back to.
                session.focus(self, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                true
            }
            PlatformInput::MouseUp(event) => {
                let Some(button) = Button::of(event.button) else {
                    return false;
                };
                let keys = virtual_keys(event.modifiers, None);
                send(button.up, keys, button.data, event.position);
                true
            }
            PlatformInput::MouseMove(event) => {
                let keys = virtual_keys(event.modifiers, event.pressed_button);
                send(COREWEBVIEW2_MOUSE_EVENT_KIND_MOVE, keys, 0, event.position);
                session.show_cursor();
                true
            }
            PlatformInput::MouseExited(_) => {
                session.mouse(
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                    0,
                    [0, 0],
                );
                true
            }
            PlatformInput::Scroll(event) => {
                let notches = match event.delta {
                    ScrollDelta::Lines(lines) => [lines.x, lines.y].map(|n| n / LINES_PER_NOTCH),
                    ScrollDelta::Pixels(pixels) => {
                        [pixels.x, pixels.y].map(|n| f32::from(n) / PIXELS_PER_NOTCH)
                    }
                };
                let keys = virtual_keys(event.modifiers, None);
                // Away from the person is positive in both; right is positive in Windows' and negative in GPUI's.
                for (kind, notches) in [
                    (COREWEBVIEW2_MOUSE_EVENT_KIND_HORIZONTAL_WHEEL, -notches[0]),
                    (COREWEBVIEW2_MOUSE_EVENT_KIND_WHEEL, notches[1]),
                ] {
                    if notches != 0. {
                        let data = (notches * WHEEL_DELTA).round() as i32;
                        send(kind, keys, data, event.position);
                    }
                }
                true
            }
            // A key here means GPUI's window has the keyboard while its focus is on the page: the page gets the next
            // ones. Not for Tab, which is on its way out.
            PlatformInput::KeyDown(event) => {
                if event.keystroke.key != "tab" {
                    session.focus(self, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
                false
            }
            _ => false,
        }
    }
}

/// The page outlives its view: it goes on without one.
impl Drop for View {
    fn drop(&mut self) {
        self.with_session(|session| session.leave(self));
    }
}

/// A wheel notch in SendMouseInput's mouseData (WHEEL_DELTA), and the lines GPUI turns it into (Windows' default).
const WHEEL_DELTA: f32 = 120.;
const LINES_PER_NOTCH: f32 = 3.;
/// What a notch scrolls in Chromium on Windows: 3 lines of 100 / 3 px. A precise touchpad's pixel deltas use it.
const PIXELS_PER_NOTCH: f32 = 100.;

/// A GPUI button as WebView2's events, its virtual key while held, and the data that tells the X buttons apart.
struct Button {
    button: MouseButton,
    down: COREWEBVIEW2_MOUSE_EVENT_KIND,
    up: COREWEBVIEW2_MOUSE_EVENT_KIND,
    double: COREWEBVIEW2_MOUSE_EVENT_KIND,
    keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS,
    data: i32,
}

impl Button {
    fn of(button: MouseButton) -> Option<&'static Self> {
        BUTTONS.iter().find(|row| row.button == button)
    }
}

/// Extend with a row per button.
const BUTTONS: [Button; 5] = [
    Button {
        button: MouseButton::Left,
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_LEFT_BUTTON,
        data: 0,
    },
    Button {
        button: MouseButton::Right,
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_RIGHT_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_RIGHT_BUTTON,
        data: 0,
    },
    Button {
        button: MouseButton::Middle,
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_MIDDLE_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_MIDDLE_BUTTON,
        data: 0,
    },
    Button {
        button: MouseButton::Navigate(NavigationDirection::Back),
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_X_BUTTON1,
        data: 1,
    },
    Button {
        button: MouseButton::Navigate(NavigationDirection::Forward),
        down: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOWN,
        up: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_UP,
        double: COREWEBVIEW2_MOUSE_EVENT_KIND_X_BUTTON_DOUBLE_CLICK,
        keys: COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_X_BUTTON2,
        data: 2,
    },
];

/// WebView2's virtual keys for the modifiers and the button held.
fn virtual_keys(
    modifiers: Modifiers,
    held: Option<MouseButton>,
) -> COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS {
    let button = held
        .and_then(Button::of)
        .map_or(COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE, |row| row.keys);
    // (held, key) pairs; extend with a row per modifier WebView2 takes.
    [
        (modifiers.shift, COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_SHIFT),
        (
            modifiers.control,
            COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_CONTROL,
        ),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(button, |keys, (_, key)| {
        COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS(keys.0 | key.0)
    })
}
