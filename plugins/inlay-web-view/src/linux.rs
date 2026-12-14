//! `web_session` and `web_view` on the system's WPE WebKit (docs/inlay-linux.md). WebKit runs on a thread of its own
//! (linux/engine.rs) and hands its pictures straight to the view that shows the page; the view sends the person's input
//! on, the input method's text included.

mod api;
mod engine;
mod keys;
mod platform;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ops::Range;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use parallax::gpui::{
    App, Bounds, ClipboardItem, CursorStyle, FocusHandle, InputHandler, Keystroke, Modifiers,
    MouseButton, NativeView, NativeViewTabStops, NavigationDirection, Pixels, PlatformInput, Point,
    ScrollDelta, ScrollTowards, Size, UTF16Selection, Window, bounds, point, px, size,
};
use parallax_inlay::WireReader;
use parallax_inlay::linux::{self, Told};
use parallax_inlay::{
    Error, InlayEventSender, InlayImplementedInRust, LiveInlays, PictureForGlassChanged,
    ScreenProximity, ScrollableEdges, TakePictureForGlass,
};

use crate::{WebSessionCommand, WebSessionProps, WebViewProps};
use engine::{Ask, Input, Look, Order, Screen, Unit};

pub fn web_session(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    engine::start(linux::gpu(window, cx), cx);
    Ok(Rc::new(Session {
        page: event_sender.inlay_id(),
        life: RefCell::new(Life::New(event_sender.clone())),
        event_sender,
        props: RefCell::default(),
        scrollable: ScrollableEdges::default(),
    }))
}

pub fn web_view(
    event_sender: InlayEventSender,
    window: &mut Window,
    cx: &mut App,
) -> Result<Rc<dyn InlayImplementedInRust>, Error> {
    let (wake, woken) = async_channel::unbounded();
    let page = Arc::new(AtomicU32::new(0));
    let (telling, shows) = (event_sender.clone(), page.clone());
    let shown = linux::View::new(window, cx, move |told| {
        let ask = match told {
            Told::Drawn => return telling.first_frame_drawn(),
            Told::Next => Ask::Next,
            Told::Refused => Ask::Refused,
        };
        engine::ask(shows.load(Ordering::Relaxed), ask);
    })
    .map_err(Error::WindowRefusedView)?;
    let view = Rc::new_cyclic(|this| View {
        this: this.clone(),
        screen: Screen {
            frames: shown.frames(),
            event_sender,
            wake,
        },
        shown,
        page,
        scrollable: RefCell::default(),
        props: RefCell::default(),
        look: Cell::default(),
        origin: Cell::default(),
        pointer: Cell::new(Pointer::Away),
        cursor: Cell::default(),
        held: Cell::default(),
        caret: Cell::default(),
        composed: RefCell::default(),
    });
    let alive = Rc::downgrade(&view);
    window
        .spawn(cx, async move |cx| {
            while let Ok(wake) = woken.recv().await {
                let Some(view) = alive.upgrade() else {
                    return;
                };
                if cx
                    .update(|window, cx| view.woken(wake, window, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    Ok(view)
}

/// What a view does outside a frame.
pub enum Wake {
    Cursor(CursorStyle),
    /// Where the caret of the page's field is (left, top, width, height), or no field has the keyboard.
    Caret(Option<[i32; 4]>),
    /// The pointer came or went.
    Pointer,
    /// Keys wait their turn here, because a paste first reads the system's clipboard.
    Key(Input),
    Paste,
}

impl Wake {
    pub fn cursor(name: &str) -> Self {
        let known = CURSORS.iter().find(|(css, _)| *css == name);
        Self::Cursor(known.map_or(CursorStyle::Arrow, |(_, style)| *style))
    }
}

/// CSS's cursors; any other is the arrow. To add one: a row.
const CURSORS: [(&str, CursorStyle); 25] = [
    ("pointer", CursorStyle::PointingHand),
    ("text", CursorStyle::IBeam),
    ("vertical-text", CursorStyle::IBeamCursorForVerticalLayout),
    ("crosshair", CursorStyle::Crosshair),
    ("grab", CursorStyle::OpenHand),
    ("grabbing", CursorStyle::ClosedHand),
    ("move", CursorStyle::ClosedHand),
    ("w-resize", CursorStyle::ResizeLeft),
    ("e-resize", CursorStyle::ResizeRight),
    ("ew-resize", CursorStyle::ResizeLeftRight),
    ("n-resize", CursorStyle::ResizeUp),
    ("s-resize", CursorStyle::ResizeDown),
    ("ns-resize", CursorStyle::ResizeUpDown),
    ("nw-resize", CursorStyle::ResizeUpLeftDownRight),
    ("se-resize", CursorStyle::ResizeUpLeftDownRight),
    ("nwse-resize", CursorStyle::ResizeUpLeftDownRight),
    ("ne-resize", CursorStyle::ResizeUpRightDownLeft),
    ("sw-resize", CursorStyle::ResizeUpRightDownLeft),
    ("nesw-resize", CursorStyle::ResizeUpRightDownLeft),
    ("col-resize", CursorStyle::ResizeColumn),
    ("row-resize", CursorStyle::ResizeRow),
    ("not-allowed", CursorStyle::OperationNotAllowed),
    ("no-drop", CursorStyle::OperationNotAllowed),
    ("alias", CursorStyle::DragLink),
    ("copy", CursorStyle::DragCopy),
];

/// The main thread's end of a page.
struct Session {
    /// What the engine's thread knows it by: the session's own number.
    page: u32,
    event_sender: InlayEventSender,
    life: RefCell<Life>,
    props: RefCell<WebSessionProps>,
    scrollable: ScrollableEdges,
}

enum Life {
    /// Waits for its first props: `private` is read when the page is made.
    New(InlayEventSender),
    Open,
}

impl InlayImplementedInRust for Session {
    fn apply_props(&self, mask: u64, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        let props = Box::new(self.props.borrow().clone());
        let ask = match self.life.replace(Life::Open) {
            Life::New(event_sender) => Ask::Open(event_sender, props, self.scrollable.clone()),
            Life::Open => Ask::Props(mask, props),
        };
        engine::ask(self.page, ask);
        Some(())
    }

    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        let ask = match WebSessionCommand::read_from(index, from)? {
            WebSessionCommand::EvaluateJavascript(script) => {
                Ask::Evaluate(self.event_sender.clone(), script)
            }
            command => Ask::Command(command),
        };
        engine::ask(self.page, ask);
        Some(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        engine::ask(self.page, Ask::Close);
    }
}

/// Where a session's page shows.
struct View {
    this: Weak<View>,
    screen: Screen,
    shown: linux::View,
    /// The session's page; 0 for none.
    page: Arc<AtomicU32>,
    /// Which ways that page can scroll under the pointer.
    scrollable: RefCell<ScrollableEdges>,
    props: RefCell<WebViewProps>,
    look: Cell<Look>,
    /// The view's top left in the window.
    origin: Cell<Point<Pixels>>,
    pointer: Cell<Pointer>,
    cursor: Cell<CursorStyle>,
    /// The modifiers the page was last told.
    held: Cell<Modifiers>,
    /// Where the caret of the page's field is, while one has the keyboard.
    caret: Cell<Option<Bounds<Pixels>>>,
    /// The input method's text so far.
    composed: RefCell<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Pointer {
    Away,
    Over,
}

impl View {
    fn ask(&self, ask: Ask) {
        engine::ask(self.page.load(Ordering::Relaxed), ask);
    }

    fn input(&self, input: Input) {
        self.ask(Ask::Input(input));
    }

    fn look(&self, change: impl FnOnce(&mut Look)) {
        let past = self.look.get();
        let mut look = past;
        change(&mut look);
        if look != past {
            self.look.set(look);
            self.ask(Ask::Look(self.screen.clone(), look));
        }
    }

    fn wake(&self, wake: Wake) {
        self.screen.wake.try_send(wake).ok();
    }

    fn point(&self, pointer: Pointer) {
        if self.pointer.replace(pointer) != pointer {
            self.wake(Wake::Pointer);
        }
    }

    fn woken(&self, wake: Wake, window: &mut Window, cx: &mut App) {
        match wake {
            Wake::Cursor(cursor) => {
                if self.cursor.replace(cursor) != cursor {
                    window.refresh();
                }
            }
            Wake::Caret(caret) => {
                let caret = caret.map(|[x, y, width, height]| {
                    let logical = |length: i32| px(length as f32);
                    bounds(
                        point(logical(x), logical(y)),
                        size(logical(width), logical(height)),
                    )
                });
                let past = self.caret.replace(caret);
                if past.is_some() != caret.is_some() {
                    self.composed.take();
                    window.refresh();
                } else if past != caret {
                    window.invalidate_character_coordinates();
                }
            }
            Wake::Pointer => window.refresh(),
            Wake::Key(input) => self.input(input),
            Wake::Paste => {
                if let Some(text) = cx
                    .read_from_clipboard()
                    .as_ref()
                    .and_then(ClipboardItem::text)
                {
                    engine::send(Order::Clipboard(text));
                }
            }
        }
    }

    fn key(&self, kind: u32, keystroke: &Keystroke) {
        let (keycode, keysym) = keys::key(keystroke);
        self.wake(Wake::Key(Input::Key {
            kind,
            keycode,
            keysym,
            held: keys::modifiers(&keystroke.modifiers),
        }));
    }

    /// The input method's text so far, with its caret in UTF-16 units.
    fn compose(&self, text: &str, caret: usize) {
        self.composed.replace(text.to_owned());
        self.ask(Ask::Compose(text.to_owned(), caret as u32));
    }

    fn commit(&self, text: &str) {
        self.composed.take();
        self.ask(Ask::Commit(text.to_owned()));
    }
}

impl InlayImplementedInRust for View {
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        Some(self.shown.proxy())
    }

    fn native_view_attached(&self, view: &NativeView) {
        self.shown.native_view_attached(view);
    }

    fn picture_for_glass(&self, changed: PictureForGlassChanged) -> Option<TakePictureForGlass> {
        Some(self.shown.picture_for_glass(changed))
    }

    fn apply_props(
        &self,
        mask: u64,
        from: &mut WireReader,
        live_inlays: &LiveInlays,
    ) -> Option<()> {
        self.props.borrow_mut().read_changed(mask, from)?;
        let (session, transparent, insets) = {
            let props = self.props.borrow();
            (
                props.session,
                props.transparent_background,
                props.content_insets,
            )
        };
        if mask & WebViewProps::SESSION != 0 {
            self.ask(Ask::Leave(self.screen.clone()));
            let next = live_inlays.get::<Session>(session);
            let scrollable = next.as_ref().map(|next| next.scrollable.clone());
            self.scrollable.replace(scrollable.unwrap_or_default());
            let next = next.map_or(0, |next| next.page);
            self.page.store(next, Ordering::Relaxed);
            self.ask(Ask::Show(self.screen.clone(), self.look.get()));
        }
        self.look(|look| (look.transparent, look.insets) = (transparent, insets));
        Some(())
    }

    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        self.shown.screen_proximity_changed(proximity);
        // A hidden page stops painting and its timers slow down.
        self.look(|look| look.visible = proximity == ScreenProximity::Visible);
        // Out of sight, the view before this one has the page; back, this one takes it again.
        self.ask(match proximity {
            ScreenProximity::Far => Ask::Leave(self.screen.clone()),
            ScreenProximity::Near | ScreenProximity::Visible => {
                Ask::Show(self.screen.clone(), self.look.get())
            }
        });
    }

    fn reset_for_next_inlay(&self) {
        self.shown.reset_for_next_inlay();
    }

    fn view_resized(&self, size: Size<Pixels>, scale: f32) {
        self.look(|look| {
            look.size = size.map(|length| (f32::from(length).round() as i32).max(1));
            look.scale = scale;
        });
    }

    fn view_moved(&self, origin: Point<Pixels>, _: f32) {
        self.origin.set(origin);
    }

    fn keyboard_focus_changed(&self, focused: bool) {
        self.ask(Ask::Focus(focused));
    }

    fn set_cursor_and_text_input(&self, focus: &FocusHandle, window: &mut Window, cx: &mut App) {
        if self.pointer.get() == Pointer::Over {
            window.set_window_cursor_style(self.cursor.get());
        }
        if self.caret.get().is_some() {
            window.handle_input(focus, Field(self.this.clone()), cx);
        }
    }

    fn can_scroll_towards(&self, towards: ScrollTowards) -> bool {
        self.scrollable.borrow().contains(towards)
    }

    /// WebKit doesn't say that Tab went past the page's last field.
    fn tab_stops(&self) -> NativeViewTabStops {
        NativeViewTabStops::OneTabStop
    }

    fn handle_input(&self, input: &PlatformInput) -> bool {
        match input {
            PlatformInput::MouseDown(event) => {
                let at = at(event.position);
                let held = keys::modifiers(&event.modifiers);
                let Some((_, button, bit)) = BUTTONS.iter().find(|row| row.0 == event.button)
                else {
                    let MouseButton::Navigate(direction) = event.button else {
                        return false;
                    };
                    self.ask(Ask::Command(match direction {
                        NavigationDirection::Back => WebSessionCommand::GoBack,
                        NavigationDirection::Forward => WebSessionCommand::GoForward,
                    }));
                    return true;
                };
                self.input(Input::Button {
                    kind: api::WPE_EVENT_POINTER_DOWN,
                    button: *button,
                    clicks: event.click_count as u32,
                    at,
                    held: held | bit,
                });
            }
            PlatformInput::MouseUp(event) => {
                let Some((_, button, _)) = BUTTONS.iter().find(|row| row.0 == event.button) else {
                    return false;
                };
                self.input(Input::Button {
                    kind: api::WPE_EVENT_POINTER_UP,
                    button: *button,
                    clicks: 0,
                    at: at(event.position),
                    held: keys::modifiers(&event.modifiers),
                });
            }
            PlatformInput::MouseMove(event) => {
                self.point(Pointer::Over);
                let pressed = BUTTONS
                    .iter()
                    .find(|row| Some(row.0) == event.pressed_button);
                self.input(Input::Pointer {
                    kind: api::WPE_EVENT_POINTER_MOVE,
                    at: at(event.position),
                    held: keys::modifiers(&event.modifiers) | pressed.map_or(0, |row| row.2),
                });
            }
            PlatformInput::MouseExited(event) => {
                self.point(Pointer::Away);
                self.input(Input::Pointer {
                    kind: api::WPE_EVENT_POINTER_LEAVE,
                    at: at(event.position),
                    held: keys::modifiers(&event.modifiers),
                });
            }
            PlatformInput::Scroll(event) => {
                let (by, unit) = match event.delta {
                    ScrollDelta::Lines(lines) => ([lines.x, lines.y].map(f64::from), Unit::Lines),
                    ScrollDelta::Pixels(pixels) => (at(pixels), Unit::Pixels),
                };
                self.input(Input::Scroll {
                    by,
                    unit,
                    at: at(event.position),
                    held: keys::modifiers(&event.modifiers),
                });
            }
            PlatformInput::Pinch(event) => {
                self.input(Input::Magnify(1. + f64::from(event.delta)));
            }
            PlatformInput::KeyDown(event) => {
                let Keystroke { key, modifiers, .. } = &event.keystroke;
                if (modifiers.control && key == "v") || (modifiers.shift && key == "insert") {
                    self.wake(Wake::Paste);
                }
                self.key(api::WPE_EVENT_KEYBOARD_KEY_DOWN, &event.keystroke);
            }
            PlatformInput::KeyUp(event) => {
                self.key(api::WPE_EVENT_KEYBOARD_KEY_UP, &event.keystroke);
            }
            PlatformInput::ModifiersChanged(event) => {
                let past = self.held.replace(event.modifiers);
                for modifier in keys::MODIFIERS {
                    let held = (modifier.held)(&past);
                    let kind = match (held, (modifier.held)(&event.modifiers)) {
                        (false, true) => api::WPE_EVENT_KEYBOARD_KEY_DOWN,
                        (true, false) => api::WPE_EVENT_KEYBOARD_KEY_UP,
                        (true, true) | (false, false) => continue,
                    };
                    self.wake(Wake::Key(Input::Key {
                        kind,
                        keycode: modifier.keycode,
                        keysym: modifier.keysym,
                        held: keys::modifiers(&event.modifiers),
                    }));
                }
            }
            _ => return false,
        }
        true
    }
}

/// The page outlives its view: it goes on without one.
impl Drop for View {
    fn drop(&mut self) {
        self.ask(Ask::Leave(self.screen.clone()));
    }
}

/// GPUI's buttons the page hears, as WPE numbers them, and their `WPEModifiers` bits while held. The others go through
/// the page's history.
const BUTTONS: [(MouseButton, u32, u32); 3] = [
    (MouseButton::Left, 1, 1 << 8),
    (MouseButton::Middle, 2, 1 << 9),
    (MouseButton::Right, 3, 1 << 10),
];

fn at(position: Point<Pixels>) -> [f64; 2] {
    [position.x, position.y].map(f64::from)
}

/// The page's field, to the system's input method. Its text is in WebKit's process, out of reach here: GPUI sees only
/// what is being composed, as a document of its own.
struct Field(Weak<View>);

impl Field {
    fn composed(&self) -> usize {
        self.0
            .upgrade()
            .map_or(0, |view| view.composed.borrow().encode_utf16().count())
    }
}

impl InputHandler for Field {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Option<UTF16Selection> {
        let end = self.composed();
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> {
        Some(0..self.composed()).filter(|range| !range.is_empty())
    }

    fn text_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<String> {
        None
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        _: &mut App,
    ) {
        if let Some(view) = self.0.upgrade() {
            view.commit(text);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) {
        if let Some(view) = self.0.upgrade() {
            let caret = selected.map_or_else(|| text.encode_utf16().count(), |range| range.end);
            view.compose(text, caret);
        }
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut App) {
        if let Some(view) = self.0.upgrade() {
            let composed = view.composed.take();
            view.commit(&composed);
        }
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<Bounds<Pixels>> {
        let view = self.0.upgrade()?;
        let mut caret = view.caret.get()?;
        caret.origin += view.origin.get();
        Some(caret)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }
}
