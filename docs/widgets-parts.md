# Shared parts a look can add

Every part is a token in
[part_tokens.rs](../crates/widgets/src/part_tokens.rs) (`Theme::parts`) whose default is today's look, plus a
`<Widget>Part` variant the app and the theme sheet style ([widgets-styling.md](widgets-styling.md)). To add one: a
token (default off), a part variant, the one place the widget reads it, and a contract row in the widget's tests.

| Row | Token | Part | State |
|---|---|---|---|
| G1 ink | `parts.ink` (`InkKind::Ripple`, `StateLayer`) | none (the token turns it on) | done on `Button`, `SegmentedControl` segments, `ListRow`, `MenuItem` rows, `Tabs`, `TabBar` items and select options, all through `ink::pressable`: [ink.rs](../crates/widgets/src/ink.rs), Flutter's `InkRipple`, frames only while it moves. Clipped to the part's rounded corners: the state layer takes the surface's radii and corner shape, each ripple is the circle cut to the rounded rect as a path (`clipped_ripple`, `a_ripple_is_cut_to_the_rounded_surface`); a widget calls `pressable` after styling its part, so the ink reads its final corners. A widget that tracks hover passes it; the others let the layer track the pointer. |
| G4 press morph | `parts.press_morph` | `ButtonMotion::press`, `SegmentedMotion::press` | done on `Button` and `SegmentedControl` segments: [press_morph.rs](../crates/widgets/src/press_morph.rs), the radius runs rest to pressed on `theme.motion.toggle`, frames only while it moves. |
| G5 thumb | `parts.switch_thumb` (width × height for off, on, pressed, hover) | `TogglePart::ThumbIcon` | done on `Switch`: the thumb's size heads for its state's on `ToggleMotion::thumb`, centred on the round thumb's path; `icon` wraps the slot element in the `ThumbIcon` part. |
| G6 check draw-in | `parts.check` | none | done on `Checkbox`: the fill fills over the first half of `ToggleMotion::check`, the tick draws over the second. |
| G7 track | `parts.track` (`gap`, `progress_gap`, `stop_size`, `value_label`, `thumb_width`, `indicator_thickness`) | `SliderPart::{Stop, ValueLabel}`, `ProgressPart::Stop` | done on `Slider` and `ProgressBar`: a gap cuts the track into pieces around the thumbs (a bar thumb via `thumb_width`); stop dots; the value label shows over a held thumb; the indicator may be thicker than the track. |
| G8 field | `parts.field` | `TextFieldPart::{FloatingLabel, Notch}` | done: [label.rs](../crates/widgets/src/text_field/label.rs). The label (the field's `.label`) rests inside the field and moves to the border on focus or text, on `motion.focus_ring` (frames only while it moves); the placeholder fades in as it leaves. `Notch` is the label's own box in the field's fill, 4 px wider each side, so the border breaks behind it. The label sits at the field's padding: with a leading slot, restyle `FloatingLabel` (`ml`). |
| G9 menu origin | `parts.menu_open` | none | done: [part_draw.rs](../crates/widgets/src/part_draw.rs). `Popup`'s position callback records the trigger and the resolved popup (`Anchored`); `grow_from_anchor` scales the open menu, popover and select list about the edge facing the anchor (a context menu: its point) from `start_scale` to 1 with the reveal, through parallax-motion's `Look::Scale`. Submenus open as today. |
| G21 ring | `parts.ring` | none | done: `ring_style` (the one shared ring: border colour as today, or box shadows `offset` and `width` outside the border) behind `ring_and_press` and every control's focus row. `animate`: `ring_overlay`, a painted ring that shrinks in with `motion.hover` (frames only while it moves), on `Button`, the toggles, tabs, tab bar, segmented control, time and date fields and the text field; the other widgets draw the static ring. Sliders' and colour pickers' thumb rings take `ring_band`. |
| G22 stepper | `parts.stepper` | `FieldPart::Stepper` | done: [time_field.rs](../crates/widgets/src/time_field.rs). Up and down buttons beside the segments step the selected segment; each is a button node named by `SegmentLabel::{Increment, Decrement}` (new variants) that clicks and takes the Increment or Decrement action. The segments' own spin button actions are unchanged. On `SpinButton` it stacks the steppers as up and down arrows. |
| G23 arrow | `parts.arrow` | `PopoverPart::Arrow` | done: a triangle outside the surface's edge, pointing at the trigger, flipping with the resolved placement and kept `radius.lg` from the corners; the popup's offset grows by its size so the tip keeps the usual gap. Fill: the part's background, else `colors.surface`. |
| G24 `Stroke` | none | wrapper | done: [stroke.rs](../crates/widgets/src/stroke.rs) |
| G25 nested thumb | `parts.track.inner_thumb` | `SliderPart::InnerThumb` | done on `Slider`: an inner dot in the thumb, styled per state. |
| G26 `SideBorders` | none | wrapper | done: GPUI's style has per-side widths but one border colour, so a wrapper lays lines over the edges |
| G27 pill | `parts.pill` | `ListPart`, `MenuPart`, `SelectPart` `::SelectionPill` | done: a 3 x 16 pill in `colors.primary` on the leading edge of the selected list row, checked menu row and chosen select option; the part restyles it. |
| G28 arrows | `parts.scrollbar_arrows` | `ScrollbarPart::{ArrowStart, ArrowEnd}` | done: while the pointer is over the view the bar shows a triangle at each end of its track (the thumb travels between them); a click scrolls a 40 px line, clamped. |

Glass behaviours (G13, G15 to G18) are in [widgets-glass.md](widgets-glass.md).

Rows marked done are wired and has a contract row in [parts_contract.rs](../crates/widgets/src/parts_contract.rs) or its widget's tests; rows G8, G9, G21-G23, G27, G28 are still names only (the token and part exist and a theme can set them; the widget does not read them yet).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
