// Ported from longbridge/gpui-kit crates/base/src/plot/scale/sealed.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui` paths, theme and motion reads (docs/charts.md); tests left out.
/// Keeps [`PlotValue`](super::PlotValue) closed to the types it lists.
pub trait Sealed {}

impl Sealed for f32 {}
impl Sealed for f64 {}
