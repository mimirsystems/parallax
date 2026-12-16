//! Typed date entry: year, month and day segments on the time field's segment engine (gpui-base's `time_field.rs`,
//! extended after React Aria's `useDateField`; see time_field.rs for the port notes). See docs/widgets-time-field.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Empty, Entity, EventEmitter, FocusHandle,
    Focusable, IntoElement, Render, RenderOnce, SharedString, StyleRefinement, Styled,
    Subscription, Window,
};
use jiff::civil;

use crate::time_field::{
    DateOrder, FieldLook, FieldPart, SegmentCell, SegmentLabel, Segments, SegmentsEdited,
    render_segments,
};
use crate::{ActiveTheme as _, State, StateStyle};

/// A semantic notification from a [`DateFieldState`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DateFieldEvent {
    /// Typing or stepping changed the field: the date once every segment is set, else `None`.
    Change(Option<civil::Date>),
}

/// A segmented date field's state: year, month and day, each empty until typed or stepped.
///
/// The owner supplies the value with [`DateFieldState::set_date`], which does not emit; user edits emit
/// [`DateFieldEvent::Change`].
pub struct DateFieldState {
    segments: Entity<Segments>,
    _subscription: Subscription,
}

impl DateFieldState {
    /// An empty field in year, month, day order.
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let today = crate::calendar::today();
        let segments = cx.new(|cx| Segments::for_date(DateOrder::default(), today, cx));
        let subscription = cx.subscribe(&segments, |_, segments, _: &SegmentsEdited, cx| {
            let date = segments.read(cx).date();
            cx.emit(DateFieldEvent::Change(date));
        });
        Self {
            segments,
            _subscription: subscription,
        }
    }

    /// The segment order, default: [`DateOrder::Ymd`].
    pub fn order(mut self, order: DateOrder, cx: &mut App) -> Self {
        self.set_order(order, cx);
        self
    }

    /// Changes the segment order.
    pub fn set_order(&mut self, order: DateOrder, cx: &mut App) {
        self.segments.update(cx, |s, cx| {
            s.set_order(order);
            cx.notify();
        });
    }

    /// The date an arrow on an empty segment starts from (React Aria's `placeholderValue`), today until set.
    pub fn placeholder(self, date: civil::Date, cx: &mut App) -> Self {
        self.segments.update(cx, |s, _| s.set_placeholder(date));
        self
    }

    /// The date, once every segment is set.
    pub fn date(&self, cx: &App) -> Option<civil::Date> {
        self.segments.read(cx).date()
    }

    /// Whether every segment is empty.
    pub fn is_empty(&self, cx: &App) -> bool {
        self.segments.read(cx).is_empty()
    }

    /// Replaces the value (`None` empties every segment) without emitting [`DateFieldEvent::Change`].
    pub fn set_date(&mut self, date: Option<civil::Date>, cx: &mut App) {
        self.segments.update(cx, |s, cx| {
            if s.set_date(date) {
                cx.notify();
            }
        });
    }

    /// Moves keyboard focus into the field.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let focus = self.segments.read(cx).focus_handle().clone();
        focus.focus(window, cx);
    }
}

impl Focusable for DateFieldState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.segments.read(cx).focus_handle().clone()
    }
}
impl EventEmitter<DateFieldEvent> for DateFieldState {}
impl Render for DateFieldState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// A themed segmented date field: year, month and day spin buttons in the state's [`DateOrder`].
///
/// Focus selects a segment; digits fill it and move on (four for the year), Up/Down step it (an empty one takes the
/// placeholder date's value), PageUp/PageDown step by more, Home/End go to its ends, Left/Right and Tab move between
/// segments, Backspace empties it. Touch keyboards open in their number layout. Every look is the theme's.
#[derive(IntoElement)]
pub struct DateField {
    id: ElementId,
    state: Entity<DateFieldState>,
    look: FieldLook,
}

impl DateField {
    /// A field showing `state`; `id` keys its element.
    pub fn new(id: impl Into<ElementId>, state: &Entity<DateFieldState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            look: FieldLook::new(),
        }
    }

    /// The field's accessible name; each segment reads as "`<segment>, <label>`".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.look.label = Some(label.into());
        self
    }

    /// Names the segments and their empty placeholders (English until set): the field's locale.
    pub fn segment_label(mut self, label: impl Fn(SegmentLabel) -> SharedString + 'static) -> Self {
        self.look.labels = Rc::new(label);
        self
    }

    /// What stands between the segments: `-` for [`DateOrder::Ymd`], `/` for the others, until set.
    pub fn separator(mut self, separator: impl Into<SharedString>) -> Self {
        self.look.separator = Some(separator.into());
        self
    }

    /// Greys the field out, skips it on Tab and ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.look.disabled = disabled;
        self
    }

    /// Draws the field as invalid (the theme's `danger` outline): a complete date the app or picker refuses.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.look.invalid = invalid;
        self
    }

    /// Names the field's accessibility node `id` and its segments `id-year`, `id-month`, `id-day`.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.look.accessibility_id = Some(id.into());
        self
    }

    /// Styles a part in every state (docs/widgets-styling.md).
    pub fn part(mut self, part: FieldPart, build: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        self.look.parts = self.look.parts.part(part, build);
        self
    }

    /// Styles a part while the field or segment is in `state`.
    pub fn part_state(
        mut self,
        part: FieldPart,
        state: State,
        build: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        self.look.parts = self.look.parts.part_state(part, state, build);
        self
    }

    /// Draws each segment's content (its text until set); the segment keeps its semantics, presses and keys.
    pub fn render_segment(
        mut self,
        render: impl Fn(SegmentCell, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.look.segment = Some(Rc::new(render));
        self
    }
}

impl Styled for DateField {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.look.style
    }
}

impl RenderOnce for DateField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let segments = self.state.read(cx).segments.clone();
        let mut look = self.look;
        look.parts = cx.theme().styles.date_field.then(&look.parts);
        render_segments(self.id, &segments, look, window, cx)
    }
}
