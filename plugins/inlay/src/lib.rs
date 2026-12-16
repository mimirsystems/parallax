//! Inlays: real OS views inside a Parallax app. An [`Inlay`] shows a *kind* (a switch, a map, a video, a glass tab
//! bar) as an ordinary element: GPUI lays it out, clips it, and covers it with whatever is painted later, through a
//! hole of any shape. Views are pooled, made ahead, measured once, and told of a frame's changes in one batch, so the
//! cost follows what is on screen. How it works: docs/inlay.md in the Parallax repository.
//!
//! Kinds come from plugins on this crate (`parallax-inlay-controls`, …), each one spec file from which `cargo
//! parallax inlays` generates the Rust, Swift and Kotlin ends (docs/inlay-specs.md).
//!
//! `windows`, `linux` and `web` are what Parallax's own kinds share there: hidden, and outside the API's promise
//! (docs/api-stability.md).

mod asset;
mod engine;
mod group;
mod hear;
mod host;
mod icon;
mod inlay;
mod kind;
#[cfg(target_os = "linux")]
#[doc(hidden)]
pub mod linux;
mod object;
mod paint;
mod picture_for_glass;
mod scrollable_edges;
// On a target whose kinds are Rust, so nothing of the OS is needed.
#[cfg(all(
    test,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
mod tests;
mod value;
#[cfg(target_family = "wasm")]
#[doc(hidden)]
pub mod web;
#[cfg(target_os = "windows")]
#[doc(hidden)]
pub mod windows;
mod wire;

pub use asset::bundled_asset_address;
pub use group::InlayScrollGroup;
pub use host::{InlayEventSender, InlayImplementedInRust, LiveInlays};
pub use icon::InlayIcon;
pub use inlay::{Inlay, InlayCommandSender};
pub use kind::{
    InlayKind, InlayKindSpec, InlayObjectKind, InlayViewKind, InlayViewSpec, OffScreenPolicy,
    RustConstructor, SendEventToApp,
};
pub use object::{NativeObject, WeakNativeObject};
pub use parallax::visibility_lifecycle::ScreenProximity;
pub use picture_for_glass::{PictureForGlassChanged, TakePictureForGlass};
pub use scrollable_edges::ScrollableEdges;
// What a kind's generated codec is written with.
pub use value::WireReader;
#[doc(hidden)]
pub use value::{WireValue, same_on_the_wire};
pub use wire::InlayId;

/// The lifecycle table, the facade's: the native islands run on it too.
mod life {
    pub use parallax::visibility_lifecycle::{
        ScreenProximity, ViewLifecycleAction as Action, ViewLifecycleEvent as Event,
        ViewLifecyclePhase as Phase, view_lifecycle_transition as step,
    };
}

/// What can go wrong making or telling an inlay.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("this target has no OS view for `{0}`")]
    NotSupportedOnThisTarget(&'static str),
    #[error("the OS could not make a `{0}`: {1}")]
    CreationFailed(&'static str, String),
    #[error("the window cannot show the view: {0}")]
    WindowRefusedView(String),
    #[error("the `{0}` inlay has no view now")]
    NoLiveView(&'static str),
}
