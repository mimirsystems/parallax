// Ported from longbridge/gpui-kit crates/component/src/table/loading.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui` paths, theme, size, icon, scrollbar and menu reads through `kit_glue` (docs/data-table.md); tests left out.
use crate::kit_glue::{ActiveTheme, Size, h_flex, v_flex};
use parallax::gpui::{
    IntoElement, ParentElement as _, RenderOnce, Styled, prelude::FluentBuilder as _,
};
use parallax::widgets::Skeleton;

#[derive(IntoElement)]
pub(super) struct Loading {
    size: Size,
}

impl Loading {
    pub(super) fn new() -> Self {
        Self { size: Size::Medium }
    }

    pub(super) fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
}

#[derive(IntoElement)]
struct LoadingRow {
    header: bool,
    size: Size,
}

impl LoadingRow {
    fn header() -> Self {
        Self {
            header: true,
            size: Size::Medium,
        }
    }

    fn row() -> Self {
        Self {
            header: false,
            size: Size::Medium,
        }
    }

    fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for LoadingRow {
    fn render(
        self,
        _: &mut parallax::gpui::Window,
        cx: &mut parallax::gpui::App,
    ) -> impl IntoElement {
        let paddings = self.size.table_cell_padding(cx);
        let height = self.size.table_row_height(cx) * 0.5;

        h_flex()
            .gap_3()
            .h(self.size.table_row_height(cx))
            .overflow_hidden()
            .pt(paddings.top)
            .pb(paddings.bottom)
            .pl(paddings.left)
            .pr(paddings.right)
            .items_center()
            .justify_between()
            .overflow_hidden()
            .when(self.header, |this| this.bg(cx.theme().table.head))
            .when(!self.header, |this| {
                this.border_t_1().border_color(cx.theme().table.row_border)
            })
            .child(
                h_flex()
                    .gap_3()
                    .flex_1()
                    .child(
                        Skeleton::new(("table-loading-skeleton", 1usize))
                            .h(height)
                            .w_24(),
                    )
                    .child(
                        Skeleton::new(("table-loading-skeleton", 2usize))
                            .h(height)
                            .w_48(),
                    )
                    .child(
                        Skeleton::new(("table-loading-skeleton", 3usize))
                            .h(height)
                            .w_16(),
                    ),
            )
            .child(
                Skeleton::new(("table-loading-skeleton", 4usize))
                    .h(height)
                    .w_24(),
            )
    }
}

impl RenderOnce for Loading {
    fn render(
        self,
        _window: &mut parallax::gpui::Window,
        _cx: &mut parallax::gpui::App,
    ) -> impl IntoElement {
        v_flex()
            .gap_0()
            .child(LoadingRow::header().size(self.size))
            .child(LoadingRow::row().size(self.size))
            .child(LoadingRow::row().size(self.size))
            .child(LoadingRow::row().size(self.size))
            .child(LoadingRow::row().size(self.size))
    }
}
