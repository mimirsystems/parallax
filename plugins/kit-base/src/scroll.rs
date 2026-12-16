// The glue is Parallax's; the builders are the calls GPUI Kit's `scroll` module takes, over our scrollbar.
//! GPUI Kit's `Scrollbar`, `ScrollableMask` and `ScrollBounce`, as the text view and the diff viewer call them, mapped to
//! our scrollbar (`parallax-widgets`). The wheel mask and the overscroll bounce are the fork's own (patch 0017), so
//! theirs draw nothing.

use parallax::gpui::{Axis, Div, ElementId, IntoElement, div};
use parallax::widgets::{ScrollbarAxis, ScrollbarHandle, ScrollbarMode};

/// GPUI Kit's `Scrollbar` builder over the theme's scrollbar: one bar, vertical or horizontal.
pub struct Scrollbar {
    make: Box<dyn FnOnce(ElementId, Option<ScrollbarMode>) -> parallax::widgets::Scrollbar>,
    id: ElementId,
    mode: Option<ScrollbarMode>,
}

impl Scrollbar {
    fn new(axis: ScrollbarAxis, id: &'static str, handle: &(impl ScrollbarHandle + Clone)) -> Self {
        let handle = handle.clone();
        Scrollbar {
            make: Box::new(move |id, mode| {
                let bar = parallax::widgets::Scrollbar::new(id, &handle).axis(axis);
                match mode {
                    Some(mode) => bar.mode(mode),
                    None => bar,
                }
            }),
            id: id.into(),
            mode: None,
        }
    }

    pub fn vertical(handle: &(impl ScrollbarHandle + Clone)) -> Self {
        Self::new(ScrollbarAxis::Vertical, "scrollbar-vertical", handle)
    }

    pub fn horizontal(handle: &(impl ScrollbarHandle + Clone)) -> Self {
        Self::new(ScrollbarAxis::Horizontal, "scrollbar-horizontal", handle)
    }

    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// When the bar shows.
    pub fn mode(mut self, mode: ScrollbarMode) -> Self {
        self.mode = Some(mode);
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
        (self.make)(self.id, self.mode).into_element()
    }
}

/// GPUI Kit's `ScrollableMask`, which keeps a wheel from leaking to an ancestor scroller: the fork's own wheel claiming
/// stands in, so it draws nothing.
pub struct ScrollableMask;

impl ScrollableMask {
    #[allow(
        clippy::new_ret_no_self,
        reason = "GPUI Kit's `ScrollableMask::new` is a div"
    )]
    pub fn new<H: ?Sized>(_: Axis, _: &H) -> Div {
        div()
    }
}

/// GPUI Kit's `ScrollBounce`, the overscroll bounce around a list: the fork bounces every scroll area, so ours leaves the
/// list as it is.
pub struct ScrollBounce;

impl ScrollBounce {
    #[allow(
        clippy::new_ret_no_self,
        reason = "GPUI Kit's `ScrollBounce::new` wraps the rows"
    )]
    pub fn new<E>(_: impl Into<ElementId>, _: &impl ScrollbarHandle, rows: E) -> KeptRows<E> {
        KeptRows(rows)
    }

    /// Whether the editor's own stretch past its ends starts on: off, as the fork bounces every scroll area.
    pub fn enabled_by_default() -> bool {
        false
    }
}

/// The rows [`ScrollBounce`] was handed, unchanged.
pub struct KeptRows<E>(E);

impl<E> KeptRows<E> {
    pub fn enabled(self, _: bool) -> Self {
        self
    }

    /// The fork's list reports its own scrolls to the handler its state holds.
    pub fn on_scroll(self, _: impl Fn(&mut (), &mut parallax::gpui::App) + 'static) -> Self {
        self
    }
}

impl<E: IntoElement> IntoElement for KeptRows<E> {
    type Element = E::Element;

    fn into_element(self) -> Self::Element {
        self.0.into_element()
    }
}
