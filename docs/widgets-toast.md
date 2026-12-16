# Widget toasts

[`toast.rs`](../crates/widgets/src/toast.rs) and its pure core [`toast/manager.rs`](../crates/widgets/src/toast/manager.rs):
short messages above the app that go by themselves. Ported from gpui-kit's toast stack and notification list, Flutter's
`SnackBar` and `Dismissible`, with Sonner's rules ([ledgers](../third_party/gpui-kit/PORTED.md),
[Flutter](../third_party/flutter/PORTED.md), [Sonner](../third_party/sonner/PORTED.md)). The other feedback widgets:
[widgets-feedback.md](widgets-feedback.md).

```rust
Toasts::show(window, cx, Toast::new("Saved").id("saved").description("On this device.").status(Status::Success))?;
Toasts::show(window, cx, Toast::new("Deleted").action("Undo", |window, cx| undo(window, cx)))?;
Toasts::promise(window, cx, Toast::new("Uploading"), upload, |n| Toast::new(format!("{n} files")), |_| failed())?;
Toasts::configure(window, cx, |c| c.placement(parallax::gpui::Anchor::TopRight).mode(ToastMode::Queue).swipe(ToastSwipe::End))?;
Toasts::dismiss(window, cx, &"saved".into())?;
```

`Toasts` is a [`Root`](widgets-overlays.md) plugin registered by `parallax::widgets::init`, painted above dialogs and
popups (`TOAST_PRIORITY` 150), below tooltips. The stack occludes what it covers, as every overlay does, so a press on
a toast never reaches a native view or app content under it. Showing an id that shows updates that toast in place (dedupe, Sonner);
`promise` shows a spinner until the work ends, then updates the same toast.

## Behaviour

| Input or event | Result |
|---|---|
| Time | Goes after `feedback.toast.duration` (4 s, Flutter and Sonner) or `.timeout(…)`; a toast with an action stays while a screen reader runs (Flutter's `accessibleNavigation`) |
| Pointer over the toasts, focus in one, a finger or button held on one, the window hidden | Every countdown holds (Sonner); hover and focus also spread a stack out |
| Swipe by touch or mouse | Past the pan slop it follows the pointer the configured way (default: toward its edge); let go past 40 % of its size or flung (700 px/s), it goes, else springs back (Flutter's `Dismissible`) |
| F6 (`.hotkey(…)`) | Focuses the newest toast; Tab reaches its buttons. Escape closes the focused toast; focus moves to the next toast or back where it was |
| Close button, action | Close; the action runs, then closes. `on_close` hears why (`ToastCloseReason`) |
| Modes | `Stack` (Sonner: newest in front, `max_visible` 3), `Queue` (Flutter's `ScaffoldMessenger`: one at a time), `Expanded` |
| Placement | Any `Anchor`, mirrored in right to left, inside the safe area and above the on-screen keyboard (`window.insets()`); width `feedback.toast.width` capped by the window |

The countdown is one timer armed for the next deadline (no polling); motion asks for frames only while it moves.

## Screen readers

Each toast is a live region: `Role::Status` with `aria_live(Polite)`, or `Role::Alert` with `Assertive` for danger
(`.politeness(…)` overrides). Its label is the title and description (`.accessibility_label` overrides), read when it
appears or updates, without moving focus. Its buttons are `{id}-action` and `{id}-close`; the region is a group named
"Notifications"; a leaving toast is hidden.

## Look and motion

Colours: `theme.feedback.status` row of its `Status` (neutral is the inverse surface, as Material's snack bar). Glyphs
are drawn paths; `ToastIcon::Spinner` or `Custom` replace them. Reduced motion: it appears and goes at once.

| Parts (`ToastPart`) | States it sets | Motion (`ToastMotion`, from `theme.feedback.motion`) |
|---|---|---|
| `Region` (on `ToastConfig`), `Surface` (also `Styled` on `Toast`), `Icon`, `Title`, `Description`, `Action`, `Close` | `Hovered`, `Pressed` (held or swiped), `FocusVisible` (surface) | `enter` (fade and slide in), `exit`, `reflow` (stack moves, a spring), `settle` (back after a short swipe) |

`Action` and `Close` rows reach their buttons' surfaces (`ButtonPart::Surface`: fill, label colour, radius) in the
buttons' own states, so `Hovered` and `Pressed` there are the button's. Slots: `ToastIcon::Custom`, `.content(…)` (the body). Styles and motion per toast (`Toast::part`, `.motion`) or for
every toast (`ToastConfig::part`, `.motion`). Contract: [widgets-styling.md](widgets-styling.md).

## Parity

| Feature | gpui-kit | Flutter | Sonner / Radix / RN toast | Parallax |
|---|---|---|---|---|
| Queue or stack, max visible | stack | one at a time | stack, `visibleToasts` / list / one | present (`ToastMode`) |
| Update by id, promise | replace | — | `id`, `toast.promise` | present |
| Pause on hover, focus, hold, background | hover, focus | — | all four / hover, focus | present |
| Swipe to dismiss, touch and mouse | — | `Dismissible` | `swipeDirections` / `swipeDirection` | present (one direction) |
| Hotkey, Escape | — | — | alt+T / F8, Escape | present (F6) |
| Live region, assertive for errors | alert role | `liveRegion` | `aria-live` / `type` | present |
| Safe area and keyboard | — | `SafeArea`, `viewInsets` | `offset` / RN `keyboardOffset` | present |
| OS notifications | system delivery | — | — | deferred: a later plugin crate |
| Per-toast placement | `placement` | — | `position` per toaster | deferred: one region per window |
| Two-way swipe | — | `horizontal` | several directions | deferred: one direction per window |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
