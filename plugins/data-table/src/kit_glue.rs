//! What GPUI Kit's table takes from the rest of its component and base crates, mapped to Parallax's in one place, so the
//! ported files stay as GPUI Kit wrote them and a fix there diffs in. The theme is `Theme::table` and `Theme::colors`;
//! the icons are the theme's icon set; the scrollbar and the context menu are `parallax-widgets`'.

use parallax::gpui::{
    AnyElement, App, Axis, Bounds, Div, Edges, IntoElement, ParentElement, Pixels, StyleRefinement,
    Styled, Window, canvas, div, px,
};
use parallax::widgets::{ContextMenu, MenuBuilder as _, MenuItem, ScrollbarHandle};

pub use parallax::widgets::{ActiveTheme, ScrollbarMode};
pub use parallax_kit_base::StyledExt as KitStyledExt;
pub use parallax_kit_base::virtual_list::VirtualListScrollHandle;

/// A size for elements (GPUI Kit's `Size`): the row height and the cell padding of a table size are the rows of
/// [`Size::ROWS`], data, so a look can read them.
#[derive(Clone, Default, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Size(Pixels),
    XSmall,
    Small,
    #[default]
    Medium,
    Large,
}

/// A table size's row height and cell padding (top and bottom, then left and right), GPUI Kit's.
struct SizeRow {
    height: f32,
    vertical: f32,
    horizontal: f32,
}

impl Size {
    const fn row(&self) -> SizeRow {
        match self {
            Size::XSmall => SizeRow {
                height: 26.,
                vertical: 2.,
                horizontal: 4.,
            },
            Size::Small => SizeRow {
                height: 30.,
                vertical: 3.,
                horizontal: 6.,
            },
            Size::Large => SizeRow {
                height: 40.,
                vertical: 8.,
                horizontal: 12.,
            },
            Size::Medium | Size::Size(_) => SizeRow {
                height: 32.,
                vertical: 4.,
                horizontal: 8.,
            },
        }
    }

    /// The height of a table row.
    pub fn table_row_height(&self) -> Pixels {
        match self {
            Size::Size(size) => *size,
            other => px(other.row().height),
        }
    }

    /// The padding of a table cell.
    pub fn table_cell_padding(&self) -> Edges<Pixels> {
        let row = self.row();
        Edges {
            top: px(row.vertical),
            bottom: px(row.vertical),
            left: px(row.horizontal),
            right: px(row.horizontal),
        }
    }
}

/// An element with a [`Size`] (GPUI Kit's `Sizable`).
pub trait Sizable: Sized {
    fn with_size(self, size: impl Into<Size>) -> Self;

    fn small(self) -> Self {
        self.with_size(Size::Small)
    }
}

/// GPUI Kit's `StyleSized::table_cell_size`: text size and padding of a table cell.
pub trait StyleSized<T: Styled>: Sized {
    fn table_cell_size(self, size: Size) -> Self;
}

impl<T: Styled> StyleSized<T> for T {
    fn table_cell_size(self, size: Size) -> Self {
        let padding = size.table_cell_padding();
        match size {
            Size::XSmall => self.text_xs(),
            Size::Small | Size::Medium => self.text_sm(),
            Size::Large => self.text_base(),
            Size::Size(_) => self,
        }
        .pl(padding.left)
        .pr(padding.right)
        .pt(padding.top)
        .pb(padding.bottom)
    }
}

/// An element a [`Table`](crate::Table) hands its row index and size (GPUI Kit's `ChildElement`).
pub trait ChildElement: Sizable + IntoElement {
    fn with_ix(self, ix: usize) -> Self;
}

struct ChildElementOptions {
    ix: usize,
    size: Size,
}

/// A type-erased [`ChildElement`] that takes its options just before it is rendered.
pub struct AnyChildElement(Box<dyn FnOnce(ChildElementOptions) -> AnyElement>);

impl AnyChildElement {
    pub fn new(element: impl ChildElement + 'static) -> Self {
        Self(Box::new(|options| {
            element
                .with_ix(options.ix)
                .with_size(options.size)
                .into_any_element()
        }))
    }

    pub fn into_any(self, ix: usize, size: Size) -> AnyElement {
        (self.0)(ChildElementOptions { ix, size })
    }
}

/// `h_flex` and `v_flex` as GPUI Kit's `StyledExt` has them, with `refine_style`.
pub trait StyledExt: Styled + Sized {
    fn refine_style(self, style: &StyleRefinement) -> Self {
        KitStyledExt::refine_style(self, style)
    }

    fn h_flex(self) -> Self {
        self.flex().flex_row().items_center()
    }

    fn v_flex(self) -> Self {
        self.flex().flex_col()
    }
}

impl<T: Styled> StyledExt for T {}

/// A row (GPUI Kit's `h_flex`).
pub fn h_flex() -> Div {
    div().h_flex()
}

/// A column (GPUI Kit's `v_flex`).
pub fn v_flex() -> Div {
    div().v_flex()
}

/// GPUI Kit's `ElementExt::on_prepaint`: `callback` runs during prepaint with the element's resolved bounds.
pub trait ElementExt: ParentElement + Sized {
    fn on_prepaint<F>(self, callback: F) -> Self
    where
        F: FnOnce(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    {
        self.child(
            canvas(
                move |bounds, window, cx| callback(bounds, window, cx),
                |_, _, _, _| {},
            )
            // Without an inset, an absolute child starts after the padding but is still sized to the padding box.
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }
}

impl<T: ParentElement> ElementExt for T {}

/// The icons the table draws: the theme's icon set, by Lucide name.
#[derive(Clone, Copy)]
pub enum IconName {
    Inbox,
    SortAscending,
    SortDescending,
    ChevronsUpDown,
}

/// GPUI Kit's `Icon::new(name)`, which is the theme's icon of that name.
pub struct Icon;

impl Icon {
    pub fn new(name: IconName) -> parallax::icons::Icon {
        parallax::icons::icon(match name {
            IconName::Inbox => "inbox",
            IconName::SortAscending => "arrow-up-narrow-wide",
            IconName::SortDescending => "arrow-down-narrow-wide",
            IconName::ChevronsUpDown => "chevrons-up-down",
        })
    }
}

/// GPUI Kit's `Scrollbar`, on the theme's: the builder it calls, mapped onto `parallax::widgets::Scrollbar`.
pub struct Scrollbar;

impl Scrollbar {
    /// The width of a bar's track, as the theme draws it.
    pub fn width() -> Pixels {
        px(12.)
    }

    pub fn vertical(handle: &(impl ScrollbarHandle + Clone)) -> KitScrollbar {
        KitScrollbar::new(Axis::Vertical, handle)
    }

    pub fn horizontal(handle: &(impl ScrollbarHandle + Clone)) -> KitScrollbar {
        KitScrollbar::new(Axis::Horizontal, handle)
    }
}

/// One bar of a [`Scrollbar`], built the way GPUI Kit's is.
pub struct KitScrollbar(parallax::widgets::Scrollbar);

impl KitScrollbar {
    fn new(axis: Axis, handle: &(impl ScrollbarHandle + Clone)) -> Self {
        let (id, axis) = match axis {
            Axis::Vertical => (
                "table-scrollbar-vertical",
                parallax::widgets::ScrollbarAxis::Vertical,
            ),
            Axis::Horizontal => (
                "table-scrollbar-horizontal",
                parallax::widgets::ScrollbarAxis::Horizontal,
            ),
        };
        KitScrollbar(parallax::widgets::Scrollbar::new(id, handle).axis(axis))
    }

    /// Ours reads the viewport from the handle's last layout already.
    pub fn viewport_from_layout(self) -> Self {
        self
    }

    pub fn mode(self, mode: ScrollbarMode) -> Self {
        KitScrollbar(self.0.mode(mode))
    }

    /// Ours redraws with the frame.
    pub fn max_fps(self, _: u32) -> Self {
        self
    }
}

impl IntoElement for KitScrollbar {
    type Element = <parallax::widgets::Scrollbar as IntoElement>::Element;

    fn into_element(self) -> Self::Element {
        self.0.into_element()
    }
}

/// GPUI Kit's `ScrollableMask`, which keeps a wheel from leaking to an ancestor scroller. Not ported with
/// `ScrollBounce` (docs/data-table.md): it draws nothing.
pub struct ScrollableMask;

impl ScrollableMask {
    pub fn new(_: Axis, _: &impl ScrollbarHandle) -> Div {
        div()
    }
}

/// GPUI Kit's `ScrollBounce`, the overscroll bounce around a list: ours leaves the list as it is.
pub struct ScrollBounce;

impl ScrollBounce {
    pub fn new<E>(_: &'static str, _: &impl ScrollbarHandle, rows: E) -> KeptRows<E> {
        KeptRows(rows)
    }
}

/// The rows [`ScrollBounce`] was handed, unchanged.
pub struct KeptRows<E>(E);

impl<E> KeptRows<E> {
    pub fn enabled(self, _: bool) -> Self {
        self
    }
}

impl<E: IntoElement> IntoElement for KeptRows<E> {
    type Element = E::Element;

    fn into_element(self) -> Self::Element {
        self.0.into_element()
    }
}

/// A row's or column's menu, as GPUI Kit's `PopupMenu` is built: the table gives it to its delegate, which adds items.
#[derive(Default)]
pub struct PopupMenu {
    items: Vec<MenuItem>,
}

impl PopupMenu {
    /// Adds an item (or a separator: `MenuItem::separator()`).
    pub fn item(mut self, item: MenuItem) -> Self {
        self.items.push(item);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// `element` with this menu on a right click or a long press; `element` alone when the menu has no items.
    pub fn around(
        self,
        id: impl Into<parallax::gpui::ElementId>,
        element: impl IntoElement,
    ) -> AnyElement {
        if self.items.is_empty() {
            return element.into_any_element();
        }
        ContextMenu::new(id)
            .child(element)
            .items(self.items)
            .into_any_element()
    }
}

/// GPUI Kit's `focus_ring_style`: the ring is the theme's ring colour on the element's border.
pub trait FocusRing: Styled + Sized {
    fn focus_ring_style(self, _: &mut Window, cx: &mut App) -> Self {
        let theme = cx.theme();
        self.border(theme.size.focus_ring_width)
            .border_color(theme.colors.ring)
    }
}

impl<T: Styled> FocusRing for T {}
