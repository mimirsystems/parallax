//! A selection indicator that slides to the selected child of a row: a tab's underline (tabs.rs), a segmented
//! control's thumb (segmented.rs). The row tracks a GPUI `ScrollHandle`, whose last layout gives each child's
//! bounds; the indicator is an absolute child of the row, so it scrolls with the tabs. A look may stretch it along
//! its motion (G18, `GlassTokens::stretch`, docs/widgets-glass.md).

use gpui::{App, Bounds, Pixels, ScrollHandle, Window, point};
use parallax_motion::{Motion, ReduceMotion, Transition};

use crate::glass::stretch;

/// Where the indicator is: nowhere until the row has been laid out once, then a motion toward the selected child.
pub(crate) enum Indicator {
    Unplaced,
    Placed {
        motion: Motion<Bounds<Pixels>>,
        target: Bounds<Pixels>,
    },
}

impl Indicator {
    /// The indicator's bounds in the row this frame, heading for `selected`'s child (from the row's last layout):
    /// it lands there at once the first time, then moves with `transition`. `None` with nothing selected, or before the
    /// row's first layout, when it asks for one more frame. `strength` is the look's G18 stretch: the bounds lengthen
    /// along the indicator's motion by its velocity (0: they are the motion's value).
    #[allow(
        clippy::too_many_arguments,
        reason = "one call per tab row and segmented control"
    )]
    pub(crate) fn follow(
        &mut self,
        row: &ScrollHandle,
        selected: Option<usize>,
        transition: Transition,
        reduce_motion: ReduceMotion,
        strength: f32,
        window: &mut Window,
        cx: &App,
    ) -> Option<Bounds<Pixels>> {
        let selected = selected?;
        // The selected child's bounds relative to the row's own origin (where an absolute child's `left` and `top`
        // count from), in the row's unscrolled content: from the row's last layout.
        let target = row.bounds_for_item(selected).map(|child| {
            let origin = row.bounds().origin;
            Bounds::new(
                point(child.origin.x - origin.x, child.origin.y - origin.y),
                child.size,
            )
        });
        let Some(target) = target else {
            return match self {
                Indicator::Unplaced => {
                    // No layout yet (no child has bounds): draw again once it has one. A
                    // laid-out row missing this child means a stale selection, not an
                    // unlaid row: stay unplaced instead of refreshing forever.
                    if row.bounds_for_item(0).is_none() {
                        window.on_next_frame(|window, _| window.refresh());
                    }
                    None
                }
                Indicator::Placed { motion, .. } => Some(stretched(motion, strength, window, cx)),
            };
        };
        match self {
            Indicator::Unplaced => {
                *self = Indicator::Placed {
                    motion: Motion::new(target).with_reduce_motion(reduce_motion),
                    target,
                };
            }
            Indicator::Placed { motion, target: to } if *to != target => {
                *to = target;
                motion.to(target, transition);
            }
            Indicator::Placed { .. } => {}
        }
        match self {
            Indicator::Placed { motion, .. } => Some(stretched(motion, strength, window, cx)),
            Indicator::Unplaced => None,
        }
    }
}

/// The motion's bounds this frame, stretched by its velocity.
fn stretched(
    motion: &mut Motion<Bounds<Pixels>>,
    strength: f32,
    window: &mut Window,
    cx: &App,
) -> Bounds<Pixels> {
    let bounds = motion.sample(window, cx);
    stretch(bounds, motion.velocity().origin, strength)
}
