// Ported from longbridge/gpui-kit crates/base/src/text/format/mod.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: names, theme and highlighter read through `kit_glue` (docs/rich-text.md); tests left out.
pub(super) mod html;
mod html5minify;
pub(super) mod markdown;
