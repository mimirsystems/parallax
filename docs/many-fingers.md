# Many fingers at once

**TL;DR:** any number of fingers work at the same time. Two people can scroll two lists, hold a button and pinch a photo
on one screen, and none of it disturbs the rest. Apps and widgets do nothing for it.

A finger belongs to what it landed on. Two fingers on different things are two gestures; fingers on one list scroll it
together; fingers on one `on_pinch` element pinch it. A list you flung keeps gliding while you fling, tap or pan
something else, and only a finger on that list stops it.

[Patch 0213](../patches/0213-gestures-for-every-finger.patch) does it in GPUI, with Flutter's rules:

| Fingers | What happens | From |
|---|---|---|
| on different targets | each has its own tap, long press, drag, pan and fling, with its own timer | Flutter's arena per pointer |
| on one scroll view | one pan. iOS and macOS: every finger moves it, by the farthest of each frame. Elsewhere: the finger that landed last does. It ends with its last finger, whose speed is the fling's | `MultitouchDragStrategy` |
| on one button, slider or long press | the first has the press. The others add no click and cancel none; they can still pan the list around it, unless the press is claimed | `PrimaryPointerGestureRecognizer` |
| on an `on_pinch` element | all of them pinch, however many join or leave ([pinch.md](pinch.md)) | `scale.dart` |
| cancelled by the system | each one named ends; the others go on | |
| whose end never came | end as cancelled when the same id lands again | |

There is no highest number of fingers.

## Choosing how fingers share a scroll view

`GestureTuning::multitouch_drag_strategy`, filled from the [behaviour table](behaviour.md)'s row:

```rust
let mut tuning = window.gesture_tuning();
tuning.multitouch_drag_strategy = MultitouchDragStrategy::AverageBoundaryPointers;
window.set_gesture_tuning(tuning);
```

## Which finger is it?

`Window::current_touch_id()` names the finger of the event being handled, and `Window::is_touch_down(id)` says whether it
is still on the glass ([pointer-source.md](pointer-source.md#which-finger-patch-0213)). A widget that keeps state for a
press compares ids.

## How it works

`TouchGestureRecognizer` holds a list of gestures (`gestures/touch_gesture.rs`), each with its fingers, its state, its
long-press timer, the scroll it drives and what it landed on. A fling is a gesture's last state, so it lives until a
finger lands on the scroll view it moves. When a finger lands, `landing` decides from that list: a gesture of its own, part
of a pan, or nothing to do because the press is taken. When a pan starts, it takes the undecided fingers on the same
scroll view, as Flutter's drag accepts every pointer it tracks.

`gestures/multitouch_drag.rs` turns several fingers' moves into the pan's. `gestures/pinch.rs` keeps an arena per
pinching element. The window looks at the scroll of the gesture whose event it dispatches and puts it back after, so two
pans never share state.

**Differs from Flutter:** an undecided finger must pass the touch slop by itself, where Flutter adds up the movement of all
of them.

## Tests

`scripts/patch-test.sh fingers` ([patch-tests.md](patch-tests.md)):

- `gestures/many_fingers_tests.rs`: a window of lists, buttons, sliders, long-press pads, raw touch areas and pinch pads.
  `RULES` has a row per rule; each runs with 2, 3, 5 and 12 fingers lifting in three orders, and then one hand uses every
  kind of target again, so nothing stays pressed. `every_list_keeps_its_own_fling` compares glides with a glide alone.
- `gestures/multitouch_drag_tests.rs`: Flutter's strategy cases, step by step.

The widgets and the platforms, in the harnesses CI already runs:

- `parallax-widgets`, `many_fingers_tests.rs`: two of each widget that keeps touch state (slider, switch, split,
  time dial, scrollbar, carousel, swipe row, reorder list, colour area, segmented control, toast, zoom view) in one
  window, one row each. A lane per finger plays on a fake clock; every instance must end where it ends when only its own
  fingers play. Scenarios: a second, third and fifth finger on one widget, tapping, dragging, lifting before or after,
  or cancelled; two widgets dragged at once, lifting in either order, one cancelled half way. A zoom view's extra
  fingers join its pinch, so its row is two views double tapped at once. `open_scenarios` (ignored) holds what fails
  today.
- `parallax-motion`, `navigator/tests/back_shell.rs`: Cupertino's back swipe with other fingers tapping or dragging
  elsewhere. Another finger's drag on the page is the ignored test: inside a navigator every touch lands on the
  navigator's own hitbox, so fingers count as one target.
- Android: `NativeViewTouchDispatcherTest.severalFingersGoToTheirOwnViews` (two views and the page, three fingers,
  lifting in two orders, a reused id, a rejected palm, a full cancel, a lost end) and `pointer.rs` `several_fingers`
  (the id of every touch).

---
*Last updated: 2026-12-14 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
