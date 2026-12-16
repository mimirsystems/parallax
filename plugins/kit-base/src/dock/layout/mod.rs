// Ported from longbridge/gpui-kit crates/base/src/dock/layout/mod.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: `gpui` paths, theme and key reads through `kit_glue` (docs/kit-base.md); tests and fixtures left out.
mod builder;
mod edit;
mod node;
mod normalize;
mod tree;

pub use builder::DockLayout;
pub use edit::{EditResult, InsertTarget};

// `NodeKind` stays crate-private: `dock_area` reads through it to resolve slot
// sizes before a dump, but nothing outside this crate may build a node without
// going through `PaneTree`, which is what guarantees normalization always
// runs.
pub(crate) use node::NodeKind;
pub use node::{NodeId, PaneNode, PaneRef, PanelId};
pub use tree::{PaneTree, RootKind};
