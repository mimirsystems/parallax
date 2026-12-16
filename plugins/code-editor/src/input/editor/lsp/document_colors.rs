// Ported from longbridge/gpui-kit crates/base/src/input/editor/lsp/document_colors.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: names, theme and scrolling read through `kit_glue` (docs/code-editor.md); tests left out.
use anyhow::Result;
use lsp_types::ColorInformation;
use parallax::gpui::{App, Context, Hsla, Task, Window};
use ropey::Rope;
use std::ops::Range;
use std::time::Duration;

use crate::input::{EditorMode, InputBaseState, Lsp, RopeExt};

/// Maximum number of document colors accepted from a single provider response.
const MAX_DOCUMENT_COLORS: usize = 10_000;

pub trait DocumentColorProvider {
    /// Fetches document colors for the specified range.
    ///
    /// textDocument/documentColor
    ///
    /// https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/#textDocument_documentColor
    fn document_colors(
        &self,
        _text: &Rope,
        window: &mut Window,
        cx: &mut App,
    ) -> Task<Result<Vec<ColorInformation>>>;
}

fn document_colors_from_response(
    colors: &[ColorInformation],
) -> Option<Vec<(lsp_types::Range, Hsla)>> {
    if colors.len() > MAX_DOCUMENT_COLORS {
        return None;
    }

    let mut document_colors = colors
        .iter()
        .map(|info| {
            let color = parallax::gpui::Rgba {
                r: info.color.red,
                g: info.color.green,
                b: info.color.blue,
                a: info.color.alpha,
            }
            .into();

            (info.range, color)
        })
        .collect::<Vec<_>>();
    document_colors.sort_by_key(|(range, _)| range.start);

    Some(document_colors)
}

impl Lsp {
    /// Get document colors that intersect with the visible range (0-based row).
    ///
    /// Returns non-empty byte ranges and colors. Ranges that become empty or
    /// inverted after position conversion are ignored.
    pub(crate) fn document_colors_for_range(
        &self,
        text: &Rope,
        visible_range: &Range<usize>,
    ) -> Vec<(Range<usize>, Hsla)> {
        self.document_colors
            .iter()
            .filter_map(|(range, color)| {
                if (range.start.line as usize) > visible_range.end
                    || (range.end.line as usize) < visible_range.start
                {
                    return None;
                }

                let start = text.position_to_offset(&range.start);
                let end = text.position_to_offset(&range.end);
                if start >= end {
                    return None;
                }

                Some((start..end, *color))
            })
            .collect()
    }

    pub(crate) fn update_document_colors(
        &mut self,
        text: &Rope,
        window: &mut Window,
        cx: &mut Context<InputBaseState<EditorMode>>,
    ) {
        let Some(provider) = self.document_color_provider.as_ref() else {
            return;
        };

        let provider = provider.clone();
        let text = text.clone();
        let input_state = cx.entity();
        let revision = input_state.read(cx).document_revision;

        // debounce timer 100ms
        self._document_color_task = cx.spawn_in(window, async move |_, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;

            let task_result = cx
                .update(|window, cx| provider.document_colors(&text, window, cx))
                .ok();

            if let Some(task) = task_result {
                if let Ok(colors) = task.await {
                    let _ = input_state.update(cx, |input_state, cx| {
                        if input_state.document_revision != revision {
                            return;
                        }
                        let Some(document_colors) = document_colors_from_response(&colors) else {
                            return;
                        };

                        if document_colors != input_state.extras.lsp.document_colors {
                            input_state.extras.lsp.document_colors = document_colors;
                            cx.notify();
                        }
                    });
                }
            }
        });
    }
}
