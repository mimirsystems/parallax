# Spin button and split button

Two GNOME (GTK, libadwaita) controls with no other Parallax equivalent, behaviour only: every look styles them through
the theme ([widgets-styling.md](widgets-styling.md)). Facts come from the public docs
([ledger](../third_party/libadwaita/PORTED.md)); docs only, no LGPL source read.

## Spin button

[spin_button.rs](../crates/widgets/src/spin_button.rs): GtkSpinButton and AdwSpinRow's control. The app keeps a
`SpinButtonState` (as a slider's state) and listens for `SpinButtonEvent::Change`; `SpinButton::new(id, &state)` draws
a [`TextField`](widgets-text-field.md) entry, then − and +.

```rust
let copies = cx.new(|cx| SpinButtonState::new(1., "Copies", window, cx).range(1., 99.).steps(1., 10.).digits(0));
SpinButton::new("copies", &copies).accessibility_label("Copies")
```

Stepping is React Aria's number field: a step starts from the entry's text when it parses, typed or not (type 7,
press Up: 8); a value off the step grid snaps first (`safeNextStep`), steps count from the minimum, the result is
clamped and rounded to the step's precision (`snapValueToStep`, shared with the slider). The top is the last whole
step under the maximum, so an off-grid maximum is never reached; a maximum under the minimum counts as the minimum; a
zero step does not move. `wrap` (GTK) sends a step past a limit the value sits on to the other limit. Keys (useSpinButton, bound as actions in the `SpinButton` context and at the entry's depth,
so they beat its caret keys): Up and Down a step, Page Up and Page Down a page, Home and End to the ends. Typing keeps
only text that can still become a number (a minus when the range allows negatives, a point when `digits` > 0); Enter
or leaving commits it clamped and snapped, and text that does not parse reverts; leaving with the text the value put
there commits nothing (a value finer than `digits` keeps its precision). A stepper at a limit is disabled (unless
`wrap`). With the theme's `parts.stepper.enabled` (G22, [widgets-parts.md](widgets-parts.md)) the steppers are
stacked up and down arrows instead of − and +.

Screen readers: the focused entry is the spin button (React Aria's `useNumberField`, the APG spinbutton pattern), named
by `accessibility_label`, with value, minimum, maximum, step and the shown text as its value text, taking Increment and
Decrement; the steppers named "Increase" and "Decrease", out of the tab order.

| Parts | States it sets | Motion |
|---|---|---|
| `Root`, `Entry`, `Stepper` (forwarded to each stepper's `Surface`) | `Disabled` | none |

## Split button

[split_button.rs](../crates/widgets/src/split_button.rs): AdwSplitButton. A main [`Button`](widgets-button.md) joined
to an arrow button that opens a [`DropdownMenu`](widgets-menu.md) hung from its end (`Anchor::TopRight`, mirrored in
right to left). `SplitButton` implements `MenuBuilder`, so rows, the menu's name and a controlled `open` are the menu's
own builders.

```rust
SplitButton::new("open").label("Open").variant(ButtonVariant::Primary).on_click(open)
    .dropdown_label("More open options").items([MenuItem::new("Open in New Window").on_select(new_window)])
```

The joined edges (the main action's end, the arrow's start, mirrored in right to left) take the `Joint` part's
rounding, square by default: a look writes `.part(SplitButtonPart::Joint, |s| s.rounded(px(4.)))`, never physical
corners. A separator line sits between the halves.
`variant`, `size` and `disabled` apply to both halves. Screen readers: a group named by the label holding two buttons,
the main action and the arrow (named by `dropdown_label`, "More options" by default) with a menu popup, expanded while
the menu is open.

| Parts | States it sets | Motion |
|---|---|---|
| `Main`, `Arrow` (each forwarded to its button's `Surface`), `Separator`, `Joint` (the joined corners only) | the buttons' own (`Hovered`, `Pressed`, `FocusVisible`, `Disabled`; `Selected` on the open arrow) | the buttons' and the menu's |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
