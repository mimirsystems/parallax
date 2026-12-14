//! What a mouse event a widget gets really came from: one rule per [`PointerDevice`] for every widget, so a pen means
//! the same to a button's hover colour as to the tooltip over it.
//!
//! GPUI turns taps into mouse events (docs/pointer-source.md). Two questions follow:
//! - **hover:** does this hover count? React Aria's `useHover` ignores `pointerType == "touch"` (and the emulated
//!   mouse hover a tap leaves) but honours a pen, which hovers for real (Apple Pencil hover, a Windows pen in range).
//! - **press:** is this press a tap the widget's touch path already handles? Fingers and pens both send `TouchEvent`s
//!   (iOS, Android, Windows), so both of their synthesized presses belong to the touch path.

use gpui::{Pixels, PointerDevice, PointerSource, TouchId, Window, px};

/// Which pointer has a press or a drag. GPUI's listeners hear every pointer in the window, another finger's drag and
/// the mouse events of its taps among them, so whatever follows one keeps its holder and acts on that one's events only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holder {
    Mouse,
    /// A finger or a pen.
    Touch(TouchId),
}

impl Holder {
    /// The pointer whose event is being dispatched.
    pub(crate) fn current(window: &Window) -> Self {
        window
            .current_touch_id()
            .map_or(Holder::Mouse, Holder::Touch)
    }

    /// Whether this holder keeps the pointer being dispatched out: the first one has the widget, until it lifts. A
    /// finger that is up no longer does: a drag that loses (a tap, a pan) tells no one.
    pub(crate) fn blocks(self, window: &Window) -> bool {
        self != Self::current(window)
            && match self {
                Holder::Mouse => true,
                Holder::Touch(touch) => window.is_touch_down(touch),
            }
    }
}

/// How far a held mouse travels before a press becomes a drag (a carousel's pages, a time dial's hand): GPUI's own
/// drag start (`DRAG_THRESHOLD`, div.rs), which is also Flutter's `kPrecisePointerPanSlop` (constants.dart).
pub(crate) const MOUSE_SLOP: Pixels = px(2.);

/// What one device's mouse input means: whether its hover is ignored, and whether its presses come from the touch
/// path. One row per device; a new `PointerDevice` gets an arm here and a test row.
fn device_rule(device: PointerDevice) -> (bool, bool) {
    // (hover ignored, press from the touch path)
    match device {
        PointerDevice::Mouse => (false, false),
        PointerDevice::Touch => (true, true),
        PointerDevice::Pen => (false, true),
    }
}

/// Whether a hover change came from a finger, so it never shows: the event being dispatched says so or, when GPUI
/// re-checks hover while drawing (after a tap moved the pointer), the window's last input was a touch.
fn ignores_hover(source: Option<PointerSource>, last_input_was_touch: bool) -> bool {
    source.map_or(last_input_was_touch, |source| device_rule(source.device).0)
}

/// Whether the hover change being dispatched came from a finger (see the module doc): a tap leaves no hover look.
pub(crate) fn hover_by_touch(window: &Window) -> bool {
    ignores_hover(window.pointer_source(), window.last_input_was_touch())
}

/// Whether the mouse press being dispatched is a finger's or pen's tap, which the widget's touch path handles.
pub(crate) fn press_by_touch(window: &Window) -> bool {
    window
        .pointer_source()
        .is_some_and(|source| device_rule(source.device).1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_and_press_rules_per_device() {
        let source = |device| {
            Some(PointerSource {
                device,
                synthesized: true,
            })
        };
        use PointerDevice::{Mouse, Pen, Touch};
        // (name, event's device, window's last input was touch, hover ignored)
        let hover = [
            ("a mouse hovers", source(Mouse), true, false),
            (
                "a pen hovers (React Aria useHover)",
                source(Pen),
                false,
                false,
            ),
            ("a finger never hovers", source(Touch), false, true),
            ("re-checked after a tap", None, true, true),
            ("re-checked after a mouse move", None, false, false),
        ];
        for (name, source, last_touch, ignored) in hover {
            assert_eq!(ignores_hover(source, last_touch), ignored, "{name}");
        }
        // (device, press from the touch path)
        let press = [(Mouse, false), (Touch, true), (Pen, true)];
        for (device, touch_path) in press {
            assert_eq!(device_rule(device).1, touch_path, "{device:?}");
        }
    }
}
