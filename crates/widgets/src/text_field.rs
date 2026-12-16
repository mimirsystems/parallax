//! A text field on GPUI's `EntityInputHandler`, single-line or multi-line ([`TextField::multi_line`]): IME
//! composition, selection and UTF-16 ranges; Flutter's per-platform keys (`keys`), undo history and selection
//! gestures and overlay (`parallax_ext::text_selection`, every target but iOS, which keeps UIKit's); a screen reader's
//! reading and editing (`parallax_ext::text_field_a11y`); and what a form needs: a placeholder, secure input drawn
//! masked (switchable at runtime), an [`Editing`] state, a max length (Flutter's formatter), a [`MaskPattern`]
//! (gpui-base's), leading and trailing slots, helper text and an error state, focus and blur events. The text
//! scrolls inside the field to keep the caret in view, and a focused field asks the scroll views around it to show
//! it above the on-screen keyboard (patch 0111). Every look value is the theme's, restyled per part
//! ([`TextFieldPart`]). How to use it: docs/widgets-text-field.md.
//!
//! Upstream GPUI has no field outside Zed's editor (GPL, never copied): this grew from upstream's `examples/input.rs`
//! (Apache-2.0, Zed Industries) in examples/hello, and moved here in Wave 19.

mod blink_cursor;
pub mod elastic;
mod element;
mod keys;
mod label;
mod look;
mod mask_pattern;
mod parts;
#[cfg(test)]
mod tests;
mod undo;

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, ClipboardItem, Context, CursorStyle, ElementId, Entity, EntityInputHandler,
    EventEmitter, FocusHandle, Hsla, MouseButton, MouseDownEvent, Pixels, Point, ScrollHandle,
    SharedString, StyleRefinement, Styled, Subscription, TextInputConfiguration, TouchDragKind,
    UTF16Selection, Window, WindowId, div, point, prelude::*, px,
};
use parallax_ext::text_field_a11y::TextFieldA11yExt as _;

/// Semantics a widget built around a field adds to the field's node.
pub(crate) type A11yOverride =
    std::rc::Rc<dyn Fn(gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div>>;

use parallax_ext::text_formatter::{TextEditingValue, limit_length};
use parallax_ext::text_selection::{
    Field, Input, Lines, Selection, TextLayout, TextSelection, TextVisibility,
};
use parallax_platform::behaviour::{ComposingUndo, MaxLengthEnforcement, current_behaviour};
use unicode_segmentation::UnicodeSegmentation;

use crate::animate::Tracked;
use crate::part_style::{Pointer, PointerStyle, apply_part, bare};
use crate::part_tokens::LabelPlacement;
use crate::pointer::Holder;
use crate::state_style::{State, StyleSheet};
use crate::{ActiveTheme as _, StyledExt as _};
use blink_cursor::BlinkCursor;
use element::{Shaped, ShapedField, TextElement};
use keys::Family;
pub use keys::{Chord, Command, Unit};
use parts::PartLooks;
use undo::UndoHistory;

pub use blink_cursor::CursorBlink;
pub use mask_pattern::{MaskPattern, MaskToken};
pub use parallax_ext::text_field_a11y::Editing;
pub use parts::{TextFieldMotion, TextFieldPart};

/// Binds the field's keys for the host's conventions (`App::platform_info`); call once at launch.
pub fn bind_keys(cx: &mut App) {
    keys::bind(Family::of(cx.platform_info().os), cx);
}

/// What a field tells its app.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum TextFieldEvent {
    /// The user changed the text (typing, the IME, paste, cut, undo, a screen reader); [`TextField::text`] has it.
    Change,
    /// Enter (or the keyboard's action key) in a single-line field, or a multi-line field's submit chord.
    Submit,
    /// The selection or caret moved, in byte offsets.
    Select(Selection),
    /// The field gained focus.
    Focus,
    /// The field lost focus (validate here).
    Blur,
}

/// One line, or wrapped lines that grow between a least and most number of rows (Flutter's `minLines` /
/// `maxLines`), where Enter inserts a line break and `submit` (if any) submits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineMode {
    /// One line; Enter submits.
    Single,
    /// Wrapped lines; Enter inserts a line break.
    Multi {
        /// The fewest rows the field shows, even when empty.
        min_rows: usize,
        /// `None` grows without bound (in a scroll view).
        max_rows: Option<usize>,
        /// The chord that submits; `None` never submits.
        submit: Option<Chord>,
    },
}

/// Whether the next frame keeps the caret in view: inside the field only, or also by scrolling the views around it
/// (Flutter's `showOnScreen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reveal {
    Idle,
    Caret,
    OnScreen,
}

/// The platform's share sheet for text, where it has one: the text field toolbar's Share calls it with the selected
/// text. The facade sets it at launch on Android (`parallax_android::share_text`, Flutter's `PlatformPlugin.share`);
/// iOS's own edit menu shares natively; elsewhere it is unset and the toolbar offers no Share.
pub struct ShareText(pub fn(&str));

impl gpui::Global for ShareText {}

/// A slot's content, built on every render (an icon, a clear button, a unit).
type Slot = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A max length and how the target enforces it while an IME composes.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MaxLength {
    characters: usize,
    enforcement: MaxLengthEnforcement,
}

/// A text field's state (text, selection, IME composition, configuration), held in an `Entity` and rendered as the
/// field.
pub struct TextField {
    /// Element and accessibility id.
    id: SharedString,
    focus_handle: FocusHandle,
    /// UTF-8; GPUI's input handler speaks UTF-16, converted at the trait boundary. A masked field holds the masked
    /// text.
    content: String,
    /// The accessible name; `None` leaves the field unnamed (give it one, or a visible label beside it).
    label: Option<SharedString>,
    placeholder: SharedString,
    /// Shown under the field and told to screen readers as its description.
    description: Option<SharedString>,
    /// The error message while invalid; shown in the description's place.
    error: Option<SharedString>,
    required: bool,
    /// What the platform's keyboard and autofill are told about this field; `secure` also draws it masked.
    configuration: TextInputConfiguration,
    editing: Editing,
    lines: LineMode,
    /// A text area's scrollbar (one line never shows one).
    scrollbars: crate::Scrollbars,
    max_length: Option<MaxLength>,
    mask: MaskPattern,
    leading: Option<Slot>,
    trailing: Option<Slot>,
    /// The app's styles: the root box's, and per part and state.
    style: StyleRefinement,
    parts: StyleSheet<TextFieldPart>,
    motion: Option<Box<dyn Fn(TextFieldMotion) -> TextFieldMotion>>,
    /// A widget built around the field adds its semantics to the field's node (an editable combobox's role and
    /// states belong on the focused input, APG): run last on the node's element.
    a11y_override: Option<A11yOverride>,
    /// A widget built around the field restyles its parts (a search bar's borderless input): layered between the
    /// theme's sheet and the app's own rows.
    host_parts: StyleSheet<TextFieldPart>,
    /// Byte offsets; `extent` is the caret end.
    selection: Selection,
    /// The IME's composing range, in bytes.
    marked: Option<Range<usize>>,
    /// The column a run of Up/Down keeps (Flutter's `VerticalCaretMovementRun`); any other move ends the run.
    vertical_x: Option<Pixels>,
    undo: UndoHistory,
    blink: Entity<BlinkCursor>,
    /// The outline's colour (to and from the focus ring and the error colour) and the error message's opacity.
    outline: Tracked<Hsla>,
    error_opacity: Tracked<f32>,
    /// G8: the floating label's progress, 0 resting inside the field, 1 on the border.
    floated: Tracked<f32>,
    /// Flutter's selection gestures and overlay; `None` where the platform selects natively (iOS).
    selection_ui: Option<TextSelection>,
    /// Whose the selection gesture is, while there is one.
    selecting: Option<Holder>,
    /// The text last drawn (the shown text: masked when secure), `None` while the placeholder shows.
    last_layout: Option<Rc<Shaped>>,
    /// The text area last drawn.
    last_bounds: Option<gpui::Bounds<Pixels>>,
    /// Where the text (all of it, scrolled) started on screen last frame.
    last_origin: Point<Pixels>,
    /// The scroll view the text sits in: horizontal for one line, vertical for wrapped lines. GPUI's, so wheel,
    /// touchpad and finger drags (with the platform's fling and overscroll physics) scroll it.
    scroll: ScrollHandle,
    reveal: Reveal,
    /// The on-screen keyboard's inset the field last saw while focused: a change reveals the field again.
    ime_inset: Pixels,
    /// The caret (or selection) last painted while focused, reported to the IME when it moves.
    ime_caret: Option<gpui::Bounds<Pixels>>,
    /// The window whose focus, blur and closing it hears ([`TextField::listen_for_focus`]).
    _focus: Option<(WindowId, [Subscription; 3])>,
    _blink: Subscription,
}

/// Whether an edit commits or leaves composing text (the IME's marked range, and the selection in it).
enum Mark {
    Commit,
    Compose(Option<Range<usize>>),
}

/// What a toolbar button changes: a read-only field shows only the buttons that change nothing.
#[derive(Clone, Copy, PartialEq)]
enum Changes {
    Text,
    Nothing,
}

/// What a toolbar button does to the field.
type ToolbarAction = fn(&mut TextField, &mut Window, &mut Context<TextField>);

impl TextField {
    /// An empty, editable, single-line field with `id` as its element and accessibility id. Configure it with the
    /// builder methods below.
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let blink = cx.new(BlinkCursor::new);
        let behaviour = current_behaviour().ok();
        // A target without a row keeps composing text out of the history, as most rows do.
        let composing =
            behaviour.map_or(ComposingUndo::Skipped, |behaviour| behaviour.composing_undo);
        let theme = crate::Theme::try_global(cx).ok();
        let outline = theme.map_or(Hsla::default(), |theme| theme.colors.input);
        let reduce_motion = theme.map_or(parallax_motion::ReduceMotion::System, |theme| {
            theme.motion.reduce_motion
        });
        Self {
            id: id.into(),
            // A tab stop: Tab reaches the field (a disabled one tracks no focus, so Tab skips it).
            focus_handle: cx.focus_handle().tab_stop(true),
            content: String::new(),
            label: None,
            placeholder: SharedString::default(),
            description: None,
            error: None,
            required: false,
            configuration: TextInputConfiguration::default(),
            editing: Editing::Editable,
            lines: LineMode::Single,
            scrollbars: crate::Scrollbars::Auto,
            max_length: None,
            mask: MaskPattern::None,
            leading: None,
            trailing: None,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            a11y_override: None,
            host_parts: StyleSheet::default(),
            selection: Selection::default(),
            marked: None,
            vertical_x: None,
            undo: UndoHistory::new(TextEditingValue::default(), composing),
            _blink: cx.observe(&blink, |_, _, cx| cx.notify()),
            blink,
            outline: Tracked::at(outline, reduce_motion),
            error_opacity: Tracked::at(0., reduce_motion),
            floated: Tracked::at(0., reduce_motion),
            selection_ui: behaviour.and_then(|behaviour| TextSelection::for_behaviour(&behaviour)),
            selecting: None,
            last_layout: None,
            last_bounds: None,
            last_origin: Point::default(),
            scroll: ScrollHandle::new(),
            reveal: Reveal::Idle,
            ime_inset: px(0.),
            ime_caret: None,
            _focus: None,
        }
    }

    /// Its accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Changes the placeholder of a field that is already built.
    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// Shown, dimmed, while the field is empty; told to screen readers as its placeholder.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Helper text under the field (Flutter's `helperText`), its accessible description.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Starts invalid with this message (Flutter's `errorText`, React Aria's `isInvalid` + `errorMessage`).
    pub fn invalid(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// A required field: told to screen readers (AccessKit's `required`).
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// The keyboard, autofill and IME settings; `secure` makes a password field (drawn masked, never exposed to
    /// screen readers, patch 0081).
    pub fn configuration(mut self, configuration: TextInputConfiguration) -> Self {
        self.configuration = configuration;
        self
    }

    /// A multi-line field (a text area): wraps, grows from `min_rows` to `max_rows` rows (`None`: without bound),
    /// then scrolls; Enter inserts a line break, and `submit` (if any) is the Enter chord that submits instead. Not in
    /// effect while the field is secure: a password is one line (Flutter's `obscureText` ⇒ `maxLines == 1`).
    pub fn multi_line(
        mut self,
        min_rows: usize,
        max_rows: Option<usize>,
        submit: Option<Chord>,
    ) -> Self {
        self.lines = LineMode::Multi {
            min_rows: min_rows.max(1),
            max_rows,
            submit,
        };
        self
    }

    /// Whether a text area shows a scrollbar once its text outgrows `max_rows` (default by pointer type).
    pub fn scrollbar(mut self, scrollbars: crate::Scrollbars) -> Self {
        self.scrollbars = scrollbars;
        self
    }

    /// At most `characters` grapheme clusters, enforced as Flutter does on the current target
    /// (`Behaviour::max_length`; a target without a row enforces strictly).
    pub fn max_length(mut self, characters: usize) -> Self {
        let enforcement = current_behaviour().map_or(MaxLengthEnforcement::Enforced, |behaviour| {
            behaviour.max_length
        });
        self.max_length = Some(MaxLength {
            characters,
            enforcement,
        });
        self
    }

    /// Formats each committed edit with `mask`; a mask with a shape (`(999)999-9999`) also becomes the placeholder,
    /// as in gpui-base.
    pub fn mask(mut self, mask: MaskPattern) -> Self {
        if let Some(placeholder) = mask.placeholder() {
            self.placeholder = placeholder.into();
        }
        self.mask = mask;
        self
    }

    /// An element before the text (an icon, a prefix).
    pub fn leading(mut self, slot: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.leading = Some(Box::new(slot));
        self
    }

    /// An element after the text (a clear button, a reveal toggle, a unit). Its own mouse handlers should stop
    /// propagation, or a press on it also places the caret.
    pub fn trailing(
        mut self,
        slot: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.trailing = Some(Box::new(slot));
        self
    }

    /// Starts editable, read-only or disabled.
    pub fn editing(mut self, editing: Editing) -> Self {
        self.editing = editing;
        self
    }

    /// Restyles `part` (docs/widgets-styling.md).
    pub fn part(
        mut self,
        part: TextFieldPart,
        style: impl FnOnce(crate::StateStyle) -> crate::StateStyle,
    ) -> Self {
        self.parts = self.parts.part(part, style);
        self
    }

    /// Restyles `part` while the field is in `state` (`Focused`, `FocusVisible`, `Invalid`, `ReadOnly`, `Disabled`).
    pub fn part_state(
        mut self,
        part: TextFieldPart,
        state: State,
        style: impl FnOnce(crate::StateStyle) -> crate::StateStyle,
    ) -> Self {
        self.parts = self.parts.part_state(part, state, style);
        self
    }

    /// Changes the field's transitions from the theme's; applied each render, so a theme change still reaches the
    /// fields it leaves alone (a `Fn`, not the contract's one-shot `Customize`: the field is a long-lived view).
    pub fn motion(mut self, motion: impl Fn(TextFieldMotion) -> TextFieldMotion + 'static) -> Self {
        self.motion = Some(Box::new(motion));
        self
    }

    /// Sets the semantics a widget built around the field adds to its node (see `a11y_override`).
    pub(crate) fn set_a11y_override(&mut self, a11y_override: Option<A11yOverride>) {
        self.a11y_override = a11y_override;
    }

    /// Sets the part rows a widget built around the field layers under the app's (see `host_parts`).
    pub(crate) fn set_host_parts(&mut self, parts: StyleSheet<TextFieldPart>) {
        self.host_parts = parts;
    }

    /// The text as shown (a masked field's masked text: [`MaskPattern::unmask`] gives what was typed).
    pub fn text(&self) -> &str {
        &self.content
    }

    /// Whether an IME is composing (its marked text is in the field): text set from code now would cut the
    /// composition short, so a controlled field waits for it to end.
    pub(crate) fn composing(&self) -> bool {
        self.marked.is_some()
    }

    /// The selection (or caret), in byte offsets.
    pub fn selection(&self) -> Selection {
        self.selection
    }

    /// Replaces the text (no [`TextFieldEvent::Change`]: the app made it; it is an undo step), the caret at its end.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.content = self.normalize_lines(text);
        self.marked = None;
        window.notify_text_input_changed(&self.focus_handle);
        self.select(Selection::collapsed(self.content.len()), window, cx);
        self.record(cx);
    }

    /// Moves the selection, clamped to the text and its character boundaries (Flutter's controller `selection`).
    pub fn set_selection(
        &mut self,
        selection: Selection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let clamp = |offset: usize| self.content.floor_char_boundary(offset);
        let selection = Selection {
            base: clamp(selection.base),
            extent: clamp(selection.extent),
        };
        self.select(selection, window, cx);
    }

    /// Focuses the field and asks for the on-screen keyboard (an editable field's): autofocus, or moving to the
    /// next field on Submit.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if !self.editing.selects() {
            return;
        }
        window.focus(&self.focus_handle, cx);
        if self.editing.edits() {
            window.request_virtual_keyboard();
        }
    }

    /// Whether the field is editable, read-only or disabled (a widget holding the field follows its own state).
    pub(crate) fn editing_mode(&self) -> Editing {
        self.editing
    }

    /// Makes the field editable, read-only or disabled; a field disabled while focused gives up focus.
    pub fn set_editing(&mut self, editing: Editing, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = editing;
        if !editing.selects() && self.focus_handle.is_focused(window) {
            window.blur(cx);
        }
        cx.notify();
    }

    /// Changes the keyboard and autofill settings at runtime: a reveal button shows or hides a password by
    /// flipping `secure`. The platform's text input rereads them.
    pub fn set_configuration(
        &mut self,
        configuration: TextInputConfiguration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.configuration = configuration;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    /// Whether the text is drawn masked (a password field), and flips it.
    pub fn secure(&self) -> bool {
        self.configuration.secure
    }

    /// Switches masked drawing on or off at runtime (a show-password toggle).
    pub fn set_secure(&mut self, secure: bool, window: &mut Window, cx: &mut Context<Self>) {
        let configuration = TextInputConfiguration {
            secure,
            ..self.configuration.clone()
        };
        self.set_configuration(configuration, window, cx);
    }

    /// Makes the field invalid with a message, or valid again with `None`.
    pub fn set_invalid(&mut self, message: Option<SharedString>, cx: &mut Context<Self>) {
        self.error = message;
        cx.notify();
    }

    /// Changes the helper text.
    pub fn set_description(&mut self, description: Option<SharedString>, cx: &mut Context<Self>) {
        self.description = description;
        cx.notify();
    }

    fn selected(&self) -> Range<usize> {
        self.selection.start()..self.selection.end()
    }

    fn visibility(&self) -> TextVisibility {
        if self.configuration.secure {
            TextVisibility::Obscured
        } else {
            TextVisibility::Plain
        }
    }

    /// The line mode in effect: a secure field is always one line (Flutter asserts `obscureText` ⇒ `maxLines == 1`),
    /// so `multi_line` on it is ignored while it is secure and returns when it is not.
    fn line_mode(&self) -> LineMode {
        match self.configuration.secure {
            true => LineMode::Single,
            false => self.lines,
        }
    }

    fn engine_lines(&self) -> Lines {
        match self.line_mode() {
            LineMode::Single => Lines::Single,
            LineMode::Multi { .. } => Lines::Multi,
        }
    }

    /// The field as the selection engine sees it.
    fn engine_field(&self, window: &Window) -> Field {
        Field {
            selection: self.selection,
            focused: self.focus_handle.is_focused(window),
            lines: self.engine_lines(),
            text: self.visibility(),
            screen: gpui::Bounds::new(Point::default(), window.viewport_size()),
        }
    }

    /// A single-line field's line breaks become spaces; a multi-line field keeps them (`\r\n` and `\r` as `\n`).
    fn normalize_lines(&self, text: &str) -> String {
        match self.line_mode() {
            LineMode::Single => text.replace(['\n', '\r'], " "),
            LineMode::Multi { .. } => text.replace("\r\n", "\n").replace('\r', "\n"),
        }
    }

    /// The states active now, for part styles.
    fn states(&self, window: &Window) -> Vec<State> {
        let focused = self.focus_handle.is_focused(window);
        // State → whether it is active. To add a state: a row.
        [
            (State::Focused, focused),
            (
                State::FocusVisible,
                focused && window.last_input_was_keyboard(),
            ),
            (State::Invalid, self.error.is_some()),
            (State::ReadOnly, self.editing == Editing::ReadOnly),
            (State::Disabled, self.editing == Editing::Disabled),
        ]
        .into_iter()
        .filter_map(|(state, active)| active.then_some(state))
        .collect()
    }

    /// The painted parts' values: the theme's, then the app's part styles.
    fn part_looks(&self, window: &Window, cx: &App) -> PartLooks {
        let look = look::tokens(cx, self.editing);
        let parts = cx.theme().styles.text_field.then(&self.parts);
        let states = self.states(window);
        let caret = parts.resolve(TextFieldPart::Caret, &states);
        let caret_width = caret
            .size
            .width
            .and_then(|width| match width {
                gpui::Length::Definite(gpui::DefiniteLength::Absolute(
                    gpui::AbsoluteLength::Pixels(width),
                )) => Some(width),
                _ => None,
            })
            .unwrap_or(look.caret_width);
        // G8: a resting label takes the placeholder's place; the placeholder fades in as the label floats away.
        let label_floats = matches!(
            cx.theme().parts.field.label,
            LabelPlacement::Floating { .. }
        ) && self.label.is_some();
        let placeholder_opacity = match label_floats {
            true => self.floated.motion.value(),
            false => 1.,
        };
        PartLooks {
            placeholder: self
                .parts
                .resolve(TextFieldPart::Placeholder, &states)
                .text
                .color
                .unwrap_or(look.placeholder)
                .opacity(placeholder_opacity),
            caret: parts::background(&caret).unwrap_or(look.accent),
            caret_width,
            selection: parts::background(&parts.resolve(TextFieldPart::Selection, &states))
                .unwrap_or(look.selection),
        }
    }

    /// The field's transitions: the theme's, changed by the app's `motion`.
    fn resolved_motion(&self, cx: &App) -> TextFieldMotion {
        let motion = TextFieldMotion::from_theme(&cx.theme().motion);
        match &self.motion {
            Some(change) => change(motion),
            None => motion,
        }
    }

    /// Sets the selection, telling the platform and the app when it moved; the caret stays in view and steady.
    fn select(&mut self, selection: Selection, window: &mut Window, cx: &mut Context<Self>) {
        if selection != self.selection {
            self.selection = selection;
            self.vertical_x = None;
            window.notify_text_selection_changed(&self.focus_handle);
            cx.emit(TextFieldEvent::Select(selection));
            self.blink.update(cx, |blink, cx| blink.pause(cx));
            self.reveal = self.reveal.max_with(Reveal::Caret);
        }
        cx.notify();
    }

    fn move_to(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select(Selection::collapsed(offset), window, cx);
        self.selection_input(Input::Typed, window, cx);
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(index, _)| (index < offset).then_some(index))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(index, _)| (index > offset).then_some(index))
            .unwrap_or(self.content.len())
    }

    /// How a touch drag on the field competes for the touch, if at all: the selection engine's recognizer
    /// (Flutter's `TapAndHorizontalDrag` or `TapAndPan`), except where the text overflows its scroll view, whose
    /// drag scrolls it as `EditableText`'s own `Scrollable` wins its axis in Flutter's arena: an overflowing single
    /// line leaves every drag to the scroll views (horizontal scrolls the text, vertical the page); overflowing
    /// lines leave vertical drags to their scroll view and keep horizontal ones (the caret drag).
    fn touch_drag_kind(&self) -> Option<TouchDragKind> {
        let engine = self
            .selection_ui
            .as_ref()
            .map(TextSelection::touch_drag_kind);
        let overflow = self.scroll.max_offset();
        match (self.line_mode(), overflow.x > px(0.), overflow.y > px(0.)) {
            (LineMode::Single, true, _) => None,
            (LineMode::Multi { .. }, _, true) => engine.map(|_| TouchDragKind::Horizontal),
            (LineMode::Single, false, _) | (LineMode::Multi { .. }, _, false) => engine,
        }
    }

    /// The last drawn text as the selection engine's layout.
    fn layout(&self) -> ShapedField<'_> {
        let bounds = self.last_bounds.unwrap_or_default();
        ShapedField {
            content: &self.content,
            shaped: self.last_layout.as_deref(),
            bounds,
            origin: self.last_origin,
            visibility: self.visibility(),
        }
    }

    /// Where `unit` reaches from `from`, forward or back: Flutter's text boundaries. An obscured field's words are
    /// its whole line (Flutter: a password has no words).
    fn target(&self, unit: Unit, forward: bool, from: usize) -> usize {
        let unit = match (unit, self.visibility()) {
            (Unit::Word, TextVisibility::Obscured) => Unit::LineBreak,
            (unit, _) => unit,
        };
        let text = &self.content;
        // The character before and after `from`: offsets step by characters, never bytes, so a slice never splits one.
        let before = text[..from]
            .chars()
            .next_back()
            .map_or(0, |c| from - c.len_utf8());
        let after = text[from..]
            .chars()
            .next()
            .map_or(from, |c| from + c.len_utf8());
        match (unit, forward) {
            (Unit::Character, false) => self.previous_boundary(from),
            (Unit::Character, true) => self.next_boundary(from),
            (Unit::Word, false) => text
                .unicode_word_indices()
                .map(|(start, _)| start)
                .rfind(|start| *start < from)
                .unwrap_or(0),
            (Unit::Word, true) => text
                .unicode_word_indices()
                .map(|(start, word)| start + word.len())
                .find(|end| *end > from)
                .unwrap_or(text.len()),
            (Unit::LineBreak, false) => self.layout().line_at(from).start,
            (Unit::LineBreak, true) => self.layout().line_at(from).end,
            // `ToNextParagraphBoundary`: at a paragraph's edge, on to the next one's.
            (Unit::Paragraph, false) => text[..before]
                .rfind('\n')
                .map_or(0, |index| index + 1)
                .min(from),
            (Unit::Paragraph, true) => text[after..]
                .find('\n')
                .map_or(text.len(), |index| after + index)
                .max(from),
            // AppKit's: at a paragraph's edge, just the line break.
            (Unit::ParagraphOrBreak, false) => match text[..from].rfind('\n') {
                Some(index) if index + 1 == from => index,
                Some(index) => index + 1,
                None => 0,
            },
            (Unit::ParagraphOrBreak, true) => match text[from..].find('\n') {
                Some(0) => after,
                Some(index) => from + index,
                None => text.len(),
            },
            (Unit::Line | Unit::Page, _) => {
                let rows = match unit {
                    Unit::Page => self.layout().page_rows(),
                    _ => 1,
                } as isize;
                let rows = if forward { rows } else { -rows };
                // Past the first or last line: the text's start or end (Flutter's vertical run).
                self.layout()
                    .vertical(from, rows, self.vertical_x)
                    .map_or(if forward { text.len() } else { 0 }, |(offset, _)| offset)
            }
            (Unit::Document, false) => 0,
            (Unit::Document, true) => text.len(),
        }
    }

    /// Runs one key command.
    fn command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let (base, extent) = (self.selection.base, self.selection.extent);
        let vertical = |unit: Unit| matches!(unit, Unit::Line | Unit::Page);
        // The column a vertical move keeps, read before the move resets it.
        let column = self.vertical_x.unwrap_or_else(|| {
            self.layout()
                .local(extent, parallax_ext::text_selection::Affinity::Downstream)
                .x
        });
        match command {
            // A selection collapses to its edge in that direction on a character move (Flutter's
            // `collapseSelection` with a non-collapsed selection).
            Command::Move {
                unit: Unit::Character,
                forward,
            } if !self.selection.is_collapsed() => {
                let edge = if forward {
                    self.selection.end()
                } else {
                    self.selection.start()
                };
                self.move_to(edge, window, cx);
            }
            Command::Move { unit, forward } => {
                let to = self.target(unit, forward, extent);
                self.move_to(to, window, cx);
                if vertical(unit) {
                    self.vertical_x = Some(column);
                }
            }
            Command::Extend { unit, forward } => {
                let to = self.target(unit, forward, extent);
                self.select(Selection { base, extent: to }, window, cx);
                self.selection_input(Input::Typed, window, cx);
                if vertical(unit) {
                    self.vertical_x = Some(column);
                }
            }
            Command::ExtendToCaret { unit, forward } => {
                let to = self.target(unit, forward, extent);
                let crosses = (extent > base && to < base) || (extent < base && to > base);
                let to = if crosses { base } else { to };
                self.select(Selection { base, extent: to }, window, cx);
                self.selection_input(Input::Typed, window, cx);
            }
            Command::Expand { unit, forward } => {
                let (start, end) = (self.selection.start(), self.selection.end());
                let selection = match forward {
                    true => Selection {
                        base: start,
                        extent: self.target(unit, true, end),
                    },
                    false => Selection {
                        base: end,
                        extent: self.target(unit, false, start),
                    },
                };
                self.select(selection, window, cx);
                self.selection_input(Input::Typed, window, cx);
            }
            Command::Delete { unit, forward } => {
                let range = if self.selection.is_collapsed() {
                    let other = self.target(unit, forward, extent);
                    other.min(extent)..other.max(extent)
                } else {
                    self.selected()
                };
                let range = self.range_to_utf16(&range);
                self.edit(Some(range), "", Mark::Commit, window, cx);
                window.notify_text_input_changed(&self.focus_handle);
            }
            Command::Scroll { unit, forward } => {
                // A page, or all the way: the text's scroll view moves, the caret stays (macOS's Home, End, Page
                // Up and Down). Offsets are negative, as GPUI's.
                let (view, max) = (self.scroll.bounds().size, self.scroll.max_offset());
                let offset = self.scroll.offset();
                let step = |page: Pixels, max: Pixels| match unit {
                    Unit::Page => page,
                    _ => max,
                };
                let sign = if forward { -1. } else { 1. };
                let moved = match self.line_mode() {
                    LineMode::Single => point(offset.x + step(view.width, max.x) * sign, offset.y),
                    LineMode::Multi { .. } => {
                        point(offset.x, offset.y + step(view.height, max.y) * sign)
                    }
                };
                self.scroll
                    .set_offset(moved.clamp(&-max, &Point::default()));
                cx.notify();
            }
            Command::Transpose => self.transpose(window, cx),
            Command::SelectAll => {
                self.select_all(window, cx);
                self.selection_input(Input::Typed, window, cx);
            }
            Command::Cut => self.cut(window, cx),
            Command::Copy => self.copy(window, cx),
            Command::Paste => self.paste(window, cx),
            Command::Undo => {
                let now = cx.background_executor().now();
                if let Some(value) = self.undo.undo(now) {
                    self.apply_history(value, window, cx);
                }
            }
            Command::Redo => {
                let now = cx.background_executor().now();
                if let Some(value) = self.undo.redo(now) {
                    self.apply_history(value, window, cx);
                }
            }
            Command::Enter(chord) => match self.line_mode() {
                LineMode::Multi { submit, .. } if submit != Some(chord) => {
                    self.edit(None, "\n", Mark::Commit, window, cx);
                    window.notify_text_input_changed(&self.focus_handle);
                }
                LineMode::Multi { .. } | LineMode::Single => cx.emit(TextFieldEvent::Submit),
            },
        }
    }

    /// Flutter's `TransposeCharactersIntent`: swaps the graphemes around the caret (the last two at the text's end),
    /// the caret after them.
    fn transpose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selection.is_collapsed() || self.content.graphemes(true).count() < 2 {
            return;
        }
        let caret = self.selection.extent;
        let end = if caret == self.content.len() {
            caret
        } else {
            self.next_boundary(caret)
        };
        let middle = self.previous_boundary(end);
        let start = self.previous_boundary(middle);
        if start == middle {
            return;
        }
        let swapped = format!(
            "{}{}",
            &self.content[middle..end],
            &self.content[start..middle]
        );
        let range = self.range_to_utf16(&(start..end));
        self.edit(Some(range), &swapped, Mark::Commit, window, cx);
        window.notify_text_input_changed(&self.focus_handle);
    }

    /// Shows a value from the undo history (Flutter's `userUpdateTextEditingValue` from `UndoHistory.onTriggered`).
    fn apply_history(
        &mut self,
        value: TextEditingValue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let changed = value.text != self.content;
        self.content = value.text;
        self.marked = value.composing;
        window.notify_text_input_changed(&self.focus_handle);
        self.select(value.selection, window, cx);
        self.reveal = Reveal::OnScreen;
        if changed {
            cx.emit(TextFieldEvent::Change);
        }
    }

    /// Gives the undo history the field's value.
    fn record(&mut self, cx: &mut Context<Self>) {
        let value = self.value();
        let now = cx.background_executor().now();
        self.undo.push(&value, now);
    }

    /// Applies one edit: the editing state may refuse it, then the mask and the max length format it, as gpui-base's
    /// `replace_text_in_range` and Flutter's formatters do. A refused or reformatted edit tells the platform the
    /// text changed, so the IME rereads it.
    fn edit(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        mark: Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editing.edits() {
            window.notify_text_input_changed(&self.focus_handle);
            return;
        }
        let new_text = self.normalize_lines(new_text);
        let new_text = match self.mask {
            MaskPattern::Number { .. } => mask_pattern::normalize_number_input(&new_text).into(),
            MaskPattern::None | MaskPattern::Pattern { .. } => new_text,
        };
        let range = range_utf16
            .map(|range| self.range_from_utf16(&range))
            .or(self.marked.clone())
            .unwrap_or(self.selected());
        let mut text = self.content.clone();
        text.replace_range(range.clone(), &new_text);
        let inserted = range.start..range.start + new_text.len();
        let (selection, composing) = match mark {
            Mark::Commit => (Selection::collapsed(inserted.end), None),
            Mark::Compose(selected_utf16) => {
                let selected = selected_utf16.map_or(inserted.end..inserted.end, |selected| {
                    let start = byte_to_utf16(&text, inserted.start);
                    utf16_to_byte(&text, start + selected.start)
                        ..utf16_to_byte(&text, start + selected.end)
                });
                let selection = Selection {
                    base: selected.start,
                    extent: selected.end,
                };
                (selection, (!new_text.is_empty()).then_some(inserted))
            }
        };
        let proposed = TextEditingValue {
            text,
            selection,
            composing,
        };
        self.apply(proposed, window, cx);
        self.selection_input(Input::Typed, window, cx);
    }

    /// The field's value now.
    fn value(&self) -> TextEditingValue {
        TextEditingValue {
            text: self.content.clone(),
            selection: self.selection,
            composing: self.marked.clone(),
        }
    }

    /// Moves the field to `proposed` once the mask and the max length have formatted it (Flutter runs its formatters
    /// on every value change, one that only ends a composition too).
    fn apply(&mut self, proposed: TextEditingValue, window: &mut Window, cx: &mut Context<Self>) {
        let value = format(&self.mask, self.max_length, self.value(), proposed.clone());
        if value != proposed {
            window.notify_text_input_changed(&self.focus_handle);
        }
        let changed = value.text != self.content;
        self.content = value.text;
        self.marked = value.composing;
        self.select(value.selection, window, cx);
        self.record(cx);
        if changed {
            self.reveal = Reveal::OnScreen;
            cx.emit(TextFieldEvent::Change);
        }
    }

    /// Runs one pointer input through Flutter's selection engine and applies what it asks for.
    fn selection_input(&mut self, input: Input, window: &mut Window, cx: &mut Context<Self>) {
        // The engine follows one pointer: a gesture goes on and ends by the one that started it, and no other starts
        // one meanwhile.
        let current = Holder::current(window);
        let own = self.selecting == Some(current);
        let (heard, next) = match input {
            Input::Down { .. }
            | Input::DragWon { .. }
            | Input::LongPressStart { .. }
            | Input::HandleDown { .. } => {
                let open = (self.selecting).is_none_or(|holder| !holder.blocks(window));
                (open, Some(current))
            }
            Input::Move { .. } | Input::LongPressMove { .. } | Input::HandleMove { .. } => {
                (own, self.selecting)
            }
            Input::Up | Input::LongPressEnd | Input::HandleUp | Input::Cancel => (own, None),
            Input::SecondaryTap { .. } | Input::Typed | Input::Blurred => (true, self.selecting),
        };
        if !heard {
            return;
        }
        self.selecting = next;
        let field = self.engine_field(window);
        let Some(_) = self.last_bounds else {
            return;
        };
        let layout = ShapedField {
            content: &self.content,
            shaped: self.last_layout.as_deref(),
            bounds: self.last_bounds.unwrap_or_default(),
            origin: self.last_origin,
            visibility: self.visibility(),
        };
        let Some(engine) = self.selection_ui.as_mut() else {
            return;
        };
        let effects = engine.handle(input, &field, &layout);
        if let Some(selection) = effects.selection {
            self.select(selection, window, cx);
        }
        if effects.request_keyboard {
            window.focus(&self.focus_handle, cx);
            // Reopens a dismissed keyboard: Android shows it when the field gains focus, not on later taps. A
            // read-only field takes focus for its selection, never a keyboard.
            if self.editing.edits() {
                window.request_virtual_keyboard();
            }
        }
        if let Some(haptic) = effects.haptic {
            window.perform_haptic(haptic);
        }
        cx.notify();
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editing.selects() {
            return;
        }
        cx.stop_propagation();
        if self.selection_ui.is_some() {
            let device = element::pointer_device(window);
            let input = match event.button {
                MouseButton::Left => Input::Down {
                    position: event.position,
                    device,
                    tap_count: event.click_count,
                    shift: event.modifiers.shift,
                    touch_slop: window.gesture_tuning().touch_slop,
                },
                MouseButton::Right => Input::SecondaryTap {
                    position: event.position,
                    device,
                },
                // Only the left and right buttons are listened to.
                MouseButton::Middle | MouseButton::Navigate(_) => return,
            };
            return self.selection_input(input, window, cx);
        }
        // iOS: UIKit selects; a tap only places the caret.
        window.focus(&self.focus_handle, cx);
        if self.editing.edits() {
            window.request_virtual_keyboard();
        }
        let offset = match self.last_bounds {
            Some(_) => self.layout().position_for_point(event.position),
            None => self.content.len(),
        };
        self.move_to(offset, window, cx);
    }

    /// Nothing obscured is copied (Flutter's `copyEnabled`).
    fn copy(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.visibility() == TextVisibility::Plain && !self.selection.is_collapsed() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected()].to_string(),
            ));
        }
    }

    /// Flutter's `shareSelection`: the selected text to the platform's share sheet.
    /// Nothing obscured is shared, as nothing obscured is copied: a field made secure while its toolbar is up keeps
    /// its secret.
    fn share(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.visibility() == TextVisibility::Plain
            && let Some(share) = cx.try_global::<ShareText>()
        {
            (share.0)(&self.content[self.selected()]);
        }
    }

    fn cut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.edits()
            && self.visibility() == TextVisibility::Plain
            && !self.selection.is_collapsed()
        {
            self.copy(window, cx);
            self.edit(None, "", Mark::Commit, window, cx);
            window.notify_text_input_changed(&self.focus_handle);
        }
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.edit(None, &text, Mark::Commit, window, cx);
            window.notify_text_input_changed(&self.focus_handle);
        }
    }

    fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = Selection {
            base: 0,
            extent: self.content.len(),
        };
        self.select(all, window, cx);
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        byte_to_utf16(&self.content, range.start)..byte_to_utf16(&self.content, range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        utf16_to_byte(&self.content, range.start)..utf16_to_byte(&self.content, range.end)
    }

    /// Listens for focus and blur once the window is known, and again in another one (a native island's view is kept
    /// while its window closes): events, the caret's blink, revealing the field.
    fn listen_for_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = window.window_handle().window_id();
        if self._focus.as_ref().is_some_and(|(heard, _)| *heard == id) {
            return;
        }
        // The window it had closed on it, with no blur.
        if self.blink.read(cx).is_running() && !self.focus_handle.is_focused(window) {
            self.blurred(cx);
        }
        let on_focus = cx.on_focus(&self.focus_handle, window, |field, _, cx| {
            field.blink.update(cx, |blink, cx| blink.start(cx));
            field.reveal = Reveal::OnScreen;
            cx.emit(TextFieldEvent::Focus);
            cx.notify();
        });
        let on_blur = cx.on_blur(&self.focus_handle, window, |field, _, cx| field.blurred(cx));
        let blink = self.blink.downgrade();
        let on_closed = cx.on_window_closed(move |cx, closed| {
            if closed == id {
                blink.update(cx, |blink, _| blink.halt()).ok();
            }
        });
        self._focus = Some((id, [on_focus, on_blur, on_closed]));
    }

    fn blurred(&mut self, cx: &mut Context<Self>) {
        self.blink.update(cx, |blink, cx| blink.stop(cx));
        cx.emit(TextFieldEvent::Blur);
        cx.notify();
    }
}

impl Reveal {
    /// The stronger of two reveals.
    fn max_with(self, other: Reveal) -> Reveal {
        match (self, other) {
            (Reveal::OnScreen, _) | (_, Reveal::OnScreen) => Reveal::OnScreen,
            (Reveal::Caret, _) | (_, Reveal::Caret) => Reveal::Caret,
            (Reveal::Idle, Reveal::Idle) => Reveal::Idle,
        }
    }
}

impl Styled for TextField {
    /// The root box: the field and its helper text (width, margin, alignment); the bordered box is
    /// [`TextFieldPart::Field`].
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What each toolbar button the engine offers shows, does and changes (the engine picks which, in Flutter's order).
/// To add one: a row with its label, action and what it changes.
const TOOLBAR: [(
    parallax_ext::text_selection::ToolbarButton,
    &str,
    ToolbarAction,
    Changes,
); 5] = {
    use parallax_ext::text_selection::ToolbarButton;
    [
        (ToolbarButton::Cut, "Cut", TextField::cut, Changes::Text),
        (
            ToolbarButton::Copy,
            "Copy",
            TextField::copy,
            Changes::Nothing,
        ),
        (
            ToolbarButton::Paste,
            "Paste",
            TextField::paste,
            Changes::Text,
        ),
        (
            ToolbarButton::SelectAll,
            "Select all",
            TextField::select_all,
            Changes::Nothing,
        ),
        (
            ToolbarButton::Share,
            "Share",
            TextField::share,
            Changes::Nothing,
        ),
    ]
};

/// An edit from `old` to `new`, formatted: the mask first (only once composition ends: an IME's composing text is
/// not yet what was typed), refusing text it cannot hold unless the old text was already invalid (gpui-base: never
/// trap a bad default), then the max length (Flutter's `LengthLimitingTextInputFormatter`).
fn format(
    mask: &MaskPattern,
    max_length: Option<MaxLength>,
    old: TextEditingValue,
    new: TextEditingValue,
) -> TextEditingValue {
    let new = match (mask.is_none(), new.composing.is_some()) {
        (true, _) | (false, true) => new,
        (false, false) if !mask.is_valid(&new.text) && mask.is_valid(&old.text) => {
            return old;
        }
        (false, false) => {
            let masked = mask.mask(&new.text).to_string();
            // The caret keeps its place after what was typed, moved by what the mask added or took away.
            let caret = (new.selection.extent + masked.len())
                .saturating_sub(new.text.len())
                .min(masked.len());
            // The arithmetic is in bytes and the mask may insert multi-byte separators; keep the caret on a character
            // boundary so the next edit can slice there.
            let mut caret = caret;
            while !masked.is_char_boundary(caret) {
                caret -= 1;
            }
            TextEditingValue {
                text: masked,
                selection: Selection::collapsed(caret),
                composing: None,
            }
        }
    };
    match max_length {
        Some(limit) => limit_length(old, new, limit.characters, limit.enforcement),
        None => new,
    }
}

/// A byte offset in `text` as UTF-16 units.
fn byte_to_utf16(text: &str, offset: usize) -> usize {
    text[..text.floor_char_boundary(offset.min(text.len()))]
        .encode_utf16()
        .count()
}

/// A UTF-16 offset in `text` as a byte offset (the end of `text` past its last unit).
fn utf16_to_byte(text: &str, offset: usize) -> usize {
    let mut units = 0;
    for (index, character) in text.char_indices() {
        if units >= offset {
            return index;
        }
        units += character.len_utf16();
    }
    text.len()
}

impl EventEmitter<TextFieldEvent> for TextField {}

/// So an app or a composite widget (a combobox) can move focus into the field.
impl gpui::Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected()),
            reversed: self.selection.extent < self.selection.base,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editing.selects() {
            return;
        }
        let range = self.range_from_utf16(&range_utf16);
        let selection = Selection {
            base: range.start,
            extent: range.end,
        };
        self.select(selection, window, cx);
        self.selection_input(Input::Typed, window, cx);
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    /// The composition ends where it stands (Android's `finishComposingText`, macOS's `unmarkText`): the text it left
    /// is formatted now, as a commit would be, so the mask and a max length cut after composition apply. Not typing:
    /// a selection gesture in progress (the tap that ended it) goes on.
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let committed = TextEditingValue {
            composing: None,
            ..self.value()
        };
        self.apply(committed, window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(range_utf16, new_text, Mark::Commit, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(
            range_utf16,
            new_text,
            Mark::Compose(new_selected_utf16),
            window,
            cx,
        );
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _bounds: gpui::Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Bounds<Pixels>> {
        // An empty field has no shaped text: its caret is at the start (the IME and autofill still need a rect).
        let range = self.range_from_utf16(&range_utf16);
        self.layout().range_rects(range).first().copied()
    }

    /// One rectangle per row: UIKit's selection rects, where a multi-line field takes touches while editing.
    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        _bounds: gpui::Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Vec<gpui::Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        self.layout().range_rects(range)
    }

    /// A read-only or disabled field takes no typing: the platform opens no keyboard for it.
    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.editing.edits()
    }

    fn text_input_configuration(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> TextInputConfiguration {
        self.configuration.clone()
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let bounds = self.last_bounds?;
        bounds.localize(&point)?;
        self.last_layout.as_ref()?;
        let index = self.layout().position_for_point(point);
        Some(byte_to_utf16(&self.content, index))
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.listen_for_focus(window, cx);
        let look = look::tokens(cx, self.editing);
        let parts = cx
            .theme()
            .styles
            .text_field
            .then(&self.host_parts)
            .then(&self.parts);
        let motion = self.resolved_motion(cx);
        if self.blink.read(cx).policy() != motion.caret_blink {
            self.blink
                .update(cx, |blink, cx| blink.set_policy(motion.caret_blink, cx));
        }
        let scale = cx.text_scale_factor();
        let text_size = px(f32::from(look.text_size) * scale);
        // The text's line height at the field's size, as GPUI's text style works it out: the scroll view's rows.
        let line_height = {
            let mut style = window.text_style();
            style.font_size = text_size.into();
            style.line_height_in_pixels(window.rem_size())
        };
        let focused = self.focus_handle.is_focused(window);
        let editing = self.editing;
        let states = self.states(window);
        // Outline: the focus ring while focused, the danger colour while invalid, else the input border; it moves
        // with the motion's focus ring transition.
        // G21: with a ring width the field keeps its border and the ring is drawn outside it (an overlay when it animates).
        let ring = cx.theme().parts.ring;
        let page = cx.theme().colors.background;
        let outline = match (self.error.is_some(), focused, ring.width) {
            (true, _, _) => look.danger,
            (false, true, None) => look.focus_ring,
            (false, true, Some(_)) | (false, false, _) => look.border,
        };
        let overlay = crate::part_draw::ring_overlay(
            ElementId::Name(format!("{}-ring", self.id).into()),
            &self.focus_handle,
            look.radius,
            false,
            window,
            cx,
        );
        let transition = match self.error.is_some() {
            true => motion.error.clone(),
            false => motion.focus_ring.clone(),
        };
        self.outline.aim(outline, &transition, true);
        let outline = self.outline.motion.sample(window, cx);
        self.error_opacity.aim(
            if self.error.is_some() { 1. } else { 0. },
            &motion.error,
            true,
        );
        let error_opacity = self.error_opacity.motion.sample(window, cx);

        // G8: the label moves to the border once the field is focused or filled.
        let notch = self.label.is_some()
            && cx.theme().parts.field.label == LabelPlacement::Floating { notch: true };
        let floating = matches!(
            cx.theme().parts.field.label,
            LabelPlacement::Floating { .. }
        ) && self.label.is_some();
        let lifted = focused || !self.content.is_empty();
        self.floated
            .aim(f32::from(u8::from(lifted)), &motion.focus_ring, true);
        let float = self.floated.motion.sample(window, cx);
        let mut field = div()
            .id(ElementId::Name(self.id.clone()))
            .accessibility_id(self.id.clone());
        if let Some(label) = &self.label {
            field = field.aria_label(label.clone());
        }
        if !self.placeholder.is_empty() {
            field = field.aria_placeholder(self.placeholder.clone());
        }
        if let Some(description) = self.error.as_ref().or(self.description.as_ref()) {
            field = field.aria_description(description.clone());
        }
        let field = field
            .aria_invalid(self.error.is_some())
            .aria_required(self.required);
        // `text_field_a11y` gives it its role, value (masked when secure), text runs (one per line), selection and
        // editing state, and takes a screen reader's edits.
        let lines = self.engine_lines();
        // A multi-line field's text is its value too (`text_field_a11y` gives only its line runs): the web's
        // textarea and the checks read it there. Never a secure field's.
        let field = match (lines, self.configuration.secure) {
            (Lines::Multi, false) => field.aria_value(self.content.clone()),
            (Lines::Multi, true) | (Lines::Single, _) => field,
        };
        let field = field.text_field_a11y(self, lines, editing, window, cx);
        let field = match &self.a11y_override {
            Some(a11y_override) => a11y_override(field),
            None => field,
        };
        let field = if editing.selects() {
            field
                .key_context(keys::CONTEXT)
                .track_focus(&self.focus_handle)
                .cursor(CursorStyle::IBeam)
                .on_action(cx.listener(|this, command: &Command, window, cx| {
                    this.command(*command, window, cx)
                }))
                .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                .on_mouse_down(MouseButton::Right, cx.listener(Self::on_mouse_down))
        } else {
            field
        };
        let slot = |slot: &Option<Slot>, part, window: &mut Window, cx: &mut Context<Self>| {
            slot.as_ref().map(|slot| {
                div()
                    .flex_none()
                    .child(slot(window, cx))
                    .refine_style(&parts.resolve(part, &states))
            })
        };
        let leading = slot(&self.leading, TextFieldPart::Leading, window, cx);
        let trailing = slot(&self.trailing, TextFieldPart::Trailing, window, cx);
        let field = field
            .w_full()
            .flex()
            .items_center()
            .min_h(look.height)
            .px(look.padding)
            // A text area is taller than `look.height`, so its first line sits where a one-line field centres its
            // text: half the field's spare height, less the border, above and below.
            .py(match lines {
                Lines::Single => px(0.),
                Lines::Multi => ((look.height - line_height) / 2. - look.border_width).max(px(0.)),
            })
            .border(look.border_width)
            .border_color(outline)
            .rounded(look.radius)
            .bg(look.surface)
            .text_color(look.on_surface)
            .text_size(text_size)
            .when(floating || overlay.is_some(), |this| this.relative())
            .children(overlay)
            .when_some(
                ring.width.filter(|_| focused && !ring.animate),
                |this, width| {
                    this.shadow(crate::part_draw::ring_shadows(
                        ring,
                        width,
                        look.focus_ring,
                        page,
                    ))
                },
            )
            .children(self.label.clone().filter(|_| floating).map(|label| {
                let frame = label::label_frame(float, text_size, look.height, look.border_width);
                let colour = match (self.error.is_some(), focused) {
                    (true, _) => look.danger,
                    (false, true) => look.focus_ring,
                    (false, false) => look.placeholder,
                };
                div()
                    .id("floating-label")
                    .debug_selector(|| "floating-label".into())
                    .absolute()
                    .top(frame.top)
                    .left(look.padding)
                    .h(frame.line)
                    .line_height(frame.line)
                    .text_size(frame.size)
                    .text_color(colour)
                    .whitespace_nowrap()
                    .aria_hidden(true)
                    .child(label)
                    .when(notch, |this| {
                        // The label's own box, in the field's fill, breaks the border behind it.
                        this.bg(look.surface)
                            .px(label::NOTCH_PADDING)
                            .ml(-label::NOTCH_PADDING)
                            .refine_style(&parts.resolve(TextFieldPart::Notch, &states))
                    })
                    .refine_style(&parts.resolve(TextFieldPart::FloatingLabel, &states))
            }))
            .children(leading)
            .child(
                // A text area's scrollbar overlays its scroll view, so both sit in one box.
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        // The text's scroll view: GPUI's, so it scrolls by wheel, touchpad and finger with the platform's
                        // physics; the field keeps the caret in it by asking it to reveal the caret.
                        match self.line_mode() {
                            LineMode::Single => div().id("text").overflow_x_scroll(),
                            LineMode::Multi {
                                min_rows, max_rows, ..
                            } => div()
                                .id("text")
                                .overflow_y_scroll()
                                .min_h(line_height * min_rows as f32)
                                .when_some(max_rows, |this, max| {
                                    this.max_h(line_height * max.max(min_rows) as f32)
                                }),
                        }
                        .track_scroll(&self.scroll)
                        // The platform's scroll physics (flings) with no overscroll indicator: at the text's edge a drag
                        // goes on to the views around the field (patch 0111's chaining), as Android's `EditText` hands off.
                        .overscroll(gpui::overscroll::Overscroll::Bounce)
                        .flex_1()
                        .min_w_0()
                        .child(TextElement { field: cx.entity() })
                        .refine_style(&parts.resolve(TextFieldPart::Input, &states)),
                    )
                    .children(match self.line_mode() {
                        LineMode::Single => None,
                        LineMode::Multi { .. } => self.scrollbars.bar(
                            "text-scrollbar",
                            &self.scroll,
                            crate::ScrollbarAxis::Vertical,
                        ),
                    }),
            )
            .children(trailing)
            .map(|this| {
                // Hover is a paint-time state: GPUI shows the sheet's `Hovered` row while the pointer is over the field.
                let hover: &[PointerStyle] = match self.editing {
                    Editing::Disabled => &[],
                    Editing::Editable | Editing::ReadOnly => {
                        &[bare(State::Hovered, Pointer::Hover)]
                    }
                };
                apply_part(&parts, TextFieldPart::Field, this, &states, hover, None)
            });
        // Helper text, or the error message in its place (Flutter's `InputDecorator`), fading in on error.
        let helper = match (&self.error, &self.description) {
            (Some(error), _) => Some(
                div()
                    .text_color(look.danger)
                    .opacity(error_opacity)
                    .child(error.clone())
                    .refine_style(&parts.resolve(TextFieldPart::ErrorText, &states)),
            ),
            (None, Some(description)) => Some(
                div()
                    .text_color(look.helper)
                    .child(description.clone())
                    .refine_style(&parts.resolve(TextFieldPart::HelperText, &states)),
            ),
            (None, None) => None,
        }
        .map(|helper| {
            helper
                .text_size(px(f32::from(look.helper_text_size) * scale))
                .mt(look.helper_gap)
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .child(field)
            .children(helper)
            .refine_style(&self.style)
    }
}
