// The glue is Parallax's; `confine_to_cell` and the text-view parts of `GlobalState` are ported from longbridge/gpui-kit
// crates/base/src/global_state.rs @ e226cb2 (Copyright 2024 - 2026 Longbridge, Apache-2.0).
//! What GPUI Kit's rich text takes from the rest of its base and component crates, mapped to Parallax's in one place so the
//! ported files stay as GPUI Kit wrote them (docs/rich-text.md): our scrollbar and colour roles stand in for theirs; the
//! overscroll bounce and the wheel mask are the fork's own (patch 0017), so theirs stay off.

use std::cell::RefCell;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, Axis, Bounds, Div, ElementId, Entity, Global, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Point, ScrollHandle, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, div,
};
use web_time::Instant;

use crate::text::TextViewState;

pub use parallax::widgets::{ActiveTheme, ColorTokens, LayoutDirection, ScrollbarHandle, Theme};
pub use parallax_kit_base::auto_scroll::AutoScroll;
pub use parallax_kit_base::{
    AxisExt, ElementExt, StyledExt, h_flex, text_boundary, touch_selection, v_flex,
};
pub use parallax_syntax_highlighting as highlighter;

#[cfg(not(target_family = "wasm"))]
pub(crate) mod async_util {
    pub use smol::channel::{Receiver, Sender, unbounded};
}

#[cfg(target_family = "wasm")]
pub(crate) mod async_util {
    pub use async_channel::{Receiver, Sender, unbounded};
}

/// The actions the text view binds, which GPUI Kit's `input` module holds.
pub mod input {
    pub use parallax_kit_base::selection::Selection;

    parallax::gpui::actions!(
        rich_text,
        [
            /// Copies the selected text.
            Copy,
            /// Selects all the text of the view.
            SelectAll
        ]
    );
}

/// GPUI Kit's `crate::motion`: the easing curve and the timed sample the streamed text fades along, over our curves.
pub mod motion {
    use std::time::Duration;

    use parallax::motion::{Curve, Curves};

    /// A cheap, cloneable easing policy (GPUI Kit's `Easing`, the CSS ones).
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub enum Easing {
        Linear,
        Ease,
        EaseIn,
        #[default]
        EaseOut,
        EaseInOut,
    }

    impl Easing {
        pub fn sample(&self, progress: f32) -> f32 {
            let progress = progress.clamp(0.0, 1.0);
            match self {
                Self::Linear => Curves::LINEAR.transform(progress),
                Self::Ease => Curves::EASE.transform(progress),
                Self::EaseIn => Curves::EASE_IN.transform(progress),
                Self::EaseOut => Curves::EASE_OUT.transform(progress),
                Self::EaseInOut => Curves::EASE_IN_OUT.transform(progress),
            }
        }
    }

    /// Where a timed run is at one instant.
    pub struct TimingSample {
        pub directed_progress: f32,
        pub finished: bool,
    }

    /// A run of `duration` along an easing (GPUI Kit's `Timing`, without delay, iterations or direction).
    pub struct Timing {
        duration: Duration,
        easing: Easing,
    }

    impl Timing {
        pub fn new(duration: Duration) -> Self {
            Self {
                duration,
                easing: Easing::default(),
            }
        }

        pub fn ease(mut self, easing: Easing) -> Self {
            self.easing = easing;
            self
        }

        pub fn sample(&self, elapsed: Duration) -> TimingSample {
            let linear = match self.duration.is_zero() {
                true => 1.,
                false => (elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0., 1.),
            };
            TimingSample {
                directed_progress: self.easing.sample(linear),
                finished: elapsed >= self.duration,
            }
        }
    }
}
pub use motion::Easing;

/// GPUI Kit's `Size`: the four sizes of a description list.
#[derive(Clone, Default, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    XSmall,
    Small,
    #[default]
    Medium,
    Large,
    Size(Pixels),
}

/// An element with a [`Size`] (GPUI Kit's `Sizable`).
pub trait Sizable: Sized {
    fn with_size(self, size: impl Into<Size>) -> Self;
}

/// GPUI Kit's `GlobalState`, what the text view keeps of it: the view and table cell being painted, the window-level
/// selection suppression, and when a finger last went down. Created by [`crate::init`]; the popup registry is
/// `parallax-widgets`'.
pub struct GlobalState {
    suppress_text_selection: bool,
    /// The text views being prepainted or painted, innermost last. Kept apart from what views read of this global:
    /// pushing and popping as they draw is not a change of it.
    text_view_state_stack: RefCell<Vec<Entity<TextViewState>>>,
    /// The table cells being prepainted or painted, innermost last.
    table_cell_stack: RefCell<Vec<Bounds<Pixels>>>,
    /// When a finger last went down. A tap reaches controls as a mouse press; this is how they tell it from one.
    last_touch: Option<Instant>,
}

impl Global for GlobalState {}

impl GlobalState {
    fn new() -> Self {
        Self {
            suppress_text_selection: false,
            text_view_state_stack: RefCell::new(Vec::new()),
            table_cell_stack: RefCell::new(Vec::new()),
            last_touch: None,
        }
    }

    /// Records that a finger went down. Called from the touch drag GPUI offers on every touch, before it becomes a tap, a
    /// long press or a pan.
    pub fn note_touch(cx: &mut App) {
        Self::init(cx);
        Self::global_mut(cx).last_touch = Some(Instant::now());
    }

    /// Whether the press being handled came from a finger: a touch went down recently enough that the mouse events of a
    /// tap are still arriving. A double tap takes up to twice the tap interval.
    pub fn is_touch_press(cx: &App) -> bool {
        cx.try_global::<Self>()
            .and_then(|state| state.last_touch)
            .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
    }

    /// Ensures that the global exists.
    #[doc(hidden)]
    pub fn init(cx: &mut App) {
        if !cx.has_global::<Self>() {
            cx.set_global(Self::new());
        }
    }

    /// Suppresses window-level text selection for the current mouse down.
    ///
    /// Controls that own a press or drag interaction use this so the same pointer event does not also start application
    /// text selection.
    pub fn suppress_text_selection(cx: &mut App) {
        Self::init(cx);
        Self::global_mut(cx).suppress_text_selection = true;
    }

    /// Clears the current mouse-down text-selection suppression.
    #[doc(hidden)]
    pub fn reset_text_selection_suppression(cx: &mut App) {
        Self::init(cx);
        Self::global_mut(cx).suppress_text_selection = false;
    }

    /// Returns whether the current mouse down suppresses text selection.
    #[doc(hidden)]
    pub fn is_text_selection_suppressed(cx: &App) -> bool {
        Self::global(cx).suppress_text_selection
    }

    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    pub fn global_mut(cx: &mut App) -> &mut Self {
        cx.global_mut::<Self>()
    }

    pub(crate) fn text_view_state(&self) -> Option<Entity<TextViewState>> {
        self.text_view_state_stack.borrow().last().cloned()
    }

    pub(crate) fn push_text_view_state(&self, state: Entity<TextViewState>) {
        self.text_view_state_stack.borrow_mut().push(state);
    }

    pub(crate) fn pop_text_view_state(&self) {
        self.text_view_state_stack.borrow_mut().pop();
    }

    /// Enters the table cell being prepainted or painted.
    pub(crate) fn push_table_cell(&self, bounds: Bounds<Pixels>) {
        self.table_cell_stack.borrow_mut().push(bounds);
    }

    pub(crate) fn pop_table_cell(&self) {
        self.table_cell_stack.borrow_mut().pop();
    }

    /// The table cell being prepainted or painted, if any.
    pub(crate) fn table_cell(&self) -> Option<Bounds<Pixels>> {
        self.table_cell_stack.borrow().last().copied()
    }

    #[doc(hidden)]
    // Kept for compatibility; automatic order now belongs to the window's selection state.
    pub fn begin_selection_frame(&self) {}

    /// Whether a popup holds an open interaction context: `parallax-widgets`' registry is not public, so no.
    pub fn is_in_deferred_context(cx: &App) -> bool {
        false
    }
}

pub(crate) mod global_state {
    use super::*;

    /// Confines a selection to its anchor cell and excludes text in other cells.
    pub(crate) fn confine_to_cell(
        anchor_cell: Option<(Point<Pixels>, Bounds<Pixels>)>,
        painting: Option<Bounds<Pixels>>,
        anchor: Point<Pixels>,
        cursor: Point<Pixels>,
    ) -> Option<(Point<Pixels>, Point<Pixels>)> {
        let Some((_, cell)) = anchor_cell.filter(|(cell_anchor, _)| *cell_anchor == anchor) else {
            return Some((anchor, cursor));
        };
        if painting != Some(cell) {
            return None;
        }
        let cursor = parallax::gpui::point(
            cursor.x.clamp(cell.left(), cell.right()),
            cursor.y.clamp(cell.top(), cell.bottom()),
        );
        Some((anchor, cursor))
    }
}

/// GPUI Kit's `Scrollbar` builder over the theme's scrollbar.
pub struct Scrollbar {
    make: Box<dyn FnOnce(ElementId) -> parallax::widgets::Scrollbar>,
    id: ElementId,
}

impl Scrollbar {
    pub fn vertical(handle: &(impl ScrollbarHandle + Clone)) -> Self {
        let handle = handle.clone();
        Scrollbar {
            make: Box::new(move |id| parallax::widgets::Scrollbar::new(id, &handle)),
            id: "rich-text-scrollbar".into(),
        }
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Ours reads the viewport from the handle's last layout already.
    pub fn viewport_from_layout(self) -> Self {
        self
    }
}

impl IntoElement for Scrollbar {
    type Element = <parallax::widgets::Scrollbar as IntoElement>::Element;

    fn into_element(self) -> Self::Element {
        (self.make)(self.id).into_element()
    }
}

/// GPUI Kit's `ScrollBounce`, the overscroll bounce around a list: the fork bounces every scroll area (patch 0017), so
/// ours leaves the list as it is.
pub struct ScrollBounce;

impl ScrollBounce {
    #[allow(
        clippy::new_ret_no_self,
        reason = "GPUI Kit's `ScrollBounce::new` wraps the rows"
    )]
    pub fn new<E>(_: impl Into<ElementId>, _: &impl ScrollbarHandle, rows: E) -> E {
        rows
    }
}

/// GPUI Kit's `ScrollableMask`, which keeps a wheel from leaking to an ancestor scroller: the fork's own wheel claiming
/// (patch 0017) stands in, so it draws nothing.
pub struct ScrollableMask;

impl ScrollableMask {
    pub fn new(_: Axis, _: &ScrollHandle) -> Div {
        div()
    }
}

pub(crate) mod scrollable_mask {
    use super::*;

    /// GPUI Kit's `horizontal_scroll_area`, a clipped viewport that scrolls sideways; its wheel mask and rounded frame cover
    /// are left out with [`ScrollableMask`].
    pub(crate) fn horizontal_scroll_area(
        id: impl Into<ElementId>,
        scroll_handle: &ScrollHandle,
        style: &StyleRefinement,
        child: impl IntoElement,
    ) -> impl IntoElement {
        use parallax::gpui::{
            InteractiveElement as _, StatefulInteractiveElement as _, Styled as _,
        };
        div().w_full().relative().child(
            div()
                .id(id.into())
                .w_full()
                .refine_style(style)
                .overflow_hidden()
                .track_scroll(scroll_handle)
                .child(child),
        )
    }
}

/// The fonts and sizes GPUI Kit's `Theme::typography` held, from our text tokens: the code font is the first of the neutral
/// theme's monospaced families that the text system has (the window's own pick, `Root`'s, is not public), else the window's.
pub struct Typography {
    pub sans: parallax::gpui::SharedString,
    pub mono: parallax::gpui::SharedString,
    pub xs: parallax::widgets::TypeStyle,
    pub mono_md: parallax::widgets::TypeStyle,
}

pub(crate) fn typography(cx: &App) -> Typography {
    use std::sync::OnceLock;
    static MONO: OnceLock<parallax::gpui::SharedString> = OnceLock::new();
    let text = &cx.theme().text;
    let mono = MONO.get_or_init(|| {
        let have = cx.text_system().all_font_names();
        text.mono_families
            .iter()
            .find(|family| have.iter().any(|name| name == *family))
            .map_or(".SystemUIFont".into(), |family| (*family).into())
    });
    Typography {
        sans: text
            .font_family
            .clone()
            .unwrap_or_else(|| ".SystemUIFont".into()),
        mono: mono.clone(),
        xs: text.caption,
        mono_md: text.mono,
    }
}

/// GPUI Kit's `LogicalStyledExt`, the three helpers the text view calls: edges that follow the layout direction.
pub trait LogicalStyledExt: parallax::gpui::Styled + Sized {
    /// Aligns text to the start edge: `text_left` in LTR, `text_right` in RTL.
    fn text_start(self, cx: &App) -> Self {
        match LayoutDirection::global(cx).is_rtl() {
            false => self.text_left(),
            true => self.text_right(),
        }
    }

    /// Border width on the start edge.
    fn border_s(mut self, width: impl Into<parallax::gpui::AbsoluteLength>, cx: &App) -> Self {
        let width = Some(width.into());
        let widths = &mut self.style().border_widths;
        match LayoutDirection::global(cx).is_rtl() {
            false => widths.left = width,
            true => widths.right = width,
        }
        self
    }

    /// Border width on the end edge.
    fn border_e(mut self, width: impl Into<parallax::gpui::AbsoluteLength>, cx: &App) -> Self {
        let width = Some(width.into());
        let widths = &mut self.style().border_widths;
        match LayoutDirection::global(cx).is_rtl() {
            false => widths.right = width,
            true => widths.left = width,
        }
        self
    }
}

impl<T: parallax::gpui::Styled> LogicalStyledExt for T {}
