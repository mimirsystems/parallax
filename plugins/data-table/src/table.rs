// Ported from longbridge/gpui-kit crates/component/src/table/table.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui` paths, theme, size, icon, scrollbar and menu reads through `kit_glue` (docs/data-table.md); tests left out.
use crate::kit_glue::{
    ActiveTheme as _, AnyChildElement, ChildElement, Sizable, Size, StyledExt as _,
};
use parallax::gpui::{
    App, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, SharedString, StyleRefinement,
    Styled, Window, prelude::FluentBuilder as _, px,
};
use parallax_kit_base::table::Table as BaseTable;

const MIN_CELL_WIDTH: Pixels = px(100.);

/// A basic table component for directly rendering tabular data.
///
/// Unlike [`DataTable`], this is a simple, stateless, composable table
/// without virtual scrolling or column management.
///
/// Size set via [`Sizable`] is automatically propagated to all children.
///
/// # Example
///
/// ```rust,ignore
/// Table::new()
///     .small()
///     .child(TableHeader::new().child(
///         TableRow::new()
///             .child(TableHead::new().child("Name"))
///             .child(TableHead::new().child("Email"))
///     ))
///     .child(TableBody::new()
///         .child(TableRow::new()
///             .child(TableCell::new().child("John"))
///             .child(TableCell::new().child("john@example.com")))
///     )
///     .child(TableCaption::new().child("A list of recent invoices."))
/// ```
#[derive(IntoElement)]
pub struct Table {
    id: Option<ElementId>,
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyChildElement>,
    size: Size,
    accessibility_label: Option<SharedString>,
}

impl Table {
    pub fn new() -> Self {
        Self {
            id: None,
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            size: Size::default(),
            accessibility_label: None,
        }
    }

    /// Set a stable identity for the table. Without one a table is identified
    /// by its position under a kit parent, which is always the first under a
    /// plain element, so sibling tables there share one identity and the
    /// element state inside them, such as a scroll offset.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Set the name a screen reader announces for the table.
    ///
    /// A [`TableCaption`] is visible descriptive content and is not used
    /// automatically as the table's accessible name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn child(mut self, child: impl ChildElement + 'static) -> Self {
        self.children.push(AnyChildElement::new(child));
        self
    }

    pub fn children<E: ChildElement + 'static>(
        mut self,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        self.children
            .extend(children.into_iter().map(AnyChildElement::new));
        self
    }
}

impl Styled for Table {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for Table {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for Table {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl RenderOnce for Table {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.unwrap_or_else(|| ("table", self.ix).into());
        BaseTable::new(id)
            .when_some(self.accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .w_full()
            .text_sm()
            .overflow_hidden()
            .bg(cx.theme().table.background)
            .refine_style(&self.style)
            .children(
                self.children
                    .into_iter()
                    .enumerate()
                    .map(|(ix, c)| c.into_any(ix, self.size)),
            )
    }
}
