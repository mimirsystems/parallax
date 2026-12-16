//! Android accessibility: AccessKit's Android adapter (`accesskit_android` 0.7.5, ported here with the 0.25 line's
//! fixes, third_party/accesskit/PORTED.md) between GPUI's AccessKit tree and `ParallaxSurfaceView`'s
//! `AccessibilityNodeProvider`. How it fits together: docs/android-a11y.md.
//!
//! The ported files keep AccessKit's names and structure, so later AccessKit fixes diff in. `filters.rs` was one
//! re-export; it is the `filter` line below. Parallax's glue: [`A11y`] (one window's state) here, the JNI natives
//! in `natives.rs`.

#![allow(
    clippy::collapsible_if,
    reason = "AccessKit's code, kept as written so its fixes diff in"
)]

mod action;
mod adapter;
mod event;
#[cfg(target_os = "android")]
pub(crate) mod natives;
mod node;
mod stitch;
mod util;

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use gpui::A11yCallbacks;

pub(crate) use accesskit_consumer::common_filter as filter;
pub(crate) use action::PlatformAction;
pub(crate) use adapter::{Adapter, Hover};
pub(crate) use event::QueuedEvents;
#[cfg(target_os = "android")]
pub(crate) use stitch::{Importance, Stitched};

/// GPUI's accessibility callbacks for one window (`PlatformWindow::a11y_init`), as AccessKit's handlers.
pub(crate) struct Handlers(A11yCallbacks);

impl ActivationHandler for Handlers {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        (self.0.activation)()
    }
}

impl ActionHandler for Handlers {
    fn do_action(&mut self, request: ActionRequest) {
        (self.0.action)(request);
    }
}

/// One window's accessibility. `Host` is the view assistive services read through (a `GlobalRef` to
/// `ParallaxSurfaceView` on Android). Transitions: [`A11y::bind`], [`A11y::serve`], [`A11y::deactivate`];
/// [`A11y::update`] and [`A11y::active`] read it.
pub(crate) enum A11y<Host> {
    /// GPUI has not bound its callbacks yet, or never will (its accessibility is force-disabled): the view has no
    /// nodes to give.
    Unbound,
    /// Bound; no assistive service has asked for a node since the window opened or accessibility last went off.
    Inactive(Handlers),
    /// A service reads the tree: the adapter holds AccessKit's copy of GPUI's tree, `host` is the view that asked.
    Active {
        handlers: Handlers,
        adapter: Box<Adapter>,
        host: Host,
    },
}

impl<Host: Clone> A11y<Host> {
    /// `a11y_init`: GPUI binds its callbacks, once, when it opens the window.
    pub(crate) fn bind(&mut self, callbacks: A11yCallbacks) {
        *self = Self::Inactive(Handlers(callbacks));
    }

    /// A provider call from the view: the adapter that answers it, and GPUI's callbacks for it to call. The first
    /// call after `bind` or `deactivate` activates: `host()` names the view (`None` if it cannot, then nothing is
    /// served), and AccessKit asks GPUI for its tree through `Handlers`. `None` while unbound.
    pub(crate) fn serve(
        &mut self,
        host: impl FnOnce() -> Option<Host>,
    ) -> Option<(&mut Adapter, &mut Handlers)> {
        *self = match std::mem::replace(self, Self::Unbound) {
            Self::Inactive(handlers) => match host() {
                Some(host) => Self::Active {
                    handlers,
                    adapter: Box::default(),
                    host,
                },
                None => Self::Inactive(handlers),
            },
            state @ (Self::Unbound | Self::Active { .. }) => state,
        };
        self.active()
    }

    /// The adapter and GPUI's callbacks while a service reads the tree, without activating: for calls that only end
    /// what an active adapter does (touch exploration going off). `None` unless active.
    pub(crate) fn active(&mut self) -> Option<(&mut Adapter, &mut Handlers)> {
        match self {
            Self::Unbound | Self::Inactive(_) => None,
            Self::Active {
                handlers, adapter, ..
            } => Some((adapter, handlers)),
        }
    }

    /// Android's accessibility went off: AccessKit's copy of the tree goes, and GPUI stops building it.
    pub(crate) fn deactivate(&mut self) {
        *self = match std::mem::replace(self, Self::Unbound) {
            Self::Active { handlers, .. } => {
                (handlers.0.deactivation)();
                Self::Inactive(handlers)
            }
            state @ (Self::Unbound | Self::Inactive(_)) => state,
        };
    }

    /// GPUI's frame's tree: the events it raises, and the view to raise them on. `None` unless active.
    pub(crate) fn update(&mut self, update: TreeUpdate) -> Option<(QueuedEvents, Host)> {
        match self {
            Self::Unbound | Self::Inactive(_) => None,
            Self::Active { adapter, host, .. } => adapter
                .update_if_active(|| update)
                .map(|events| (events, host.clone())),
        }
    }
}

#[cfg(test)]
mod oracle;
#[cfg(test)]
mod support;
#[cfg(test)]
mod tests;
