# Styling and motion contract

Every [parallax-widgets](widgets.md) widget's look and motion can be changed by the app; nothing is locked in. The
shared pieces live in [state_style.rs](../crates/widgets/src/state_style.rs): `State`, `StateStyle` and
`StyleSheet<P>` (public), and the crate-internal `Customize<T>`. [`Button`](../crates/widgets/src/button.rs) is the
reference implementation.

## Layering (one fixed order)

the widget's theme look → the theme sheet (`theme.styles`) → instance style (GPUI `Styled` on the widget) → the app's
part styles. Within the sheets, each part's base rows, then its active state rows in `State` order (`Hovered`,
`Pressed`, `Focused`, `FocusVisible`, `Selected`, `Checked`, `Mixed`, `Open`, `Invalid`, `Busy`, `ReadOnly`,
`ScrolledUnder`) → `Disabled` last, the app's row after the sheet's for the same key. A later layer wins only for the
fields it sets.

## The theme sheet

`theme.styles` ([theme_styles.rs](../crates/widgets/src/theme_styles.rs)) holds one `StyleSheet` per widget, the
same rows an app gives one widget with `.part(…)`, applied to every widget of that kind: Flutter's component themes,
MUI's `styleOverrides`. A widget with variants holds a `VariantSheet` (`button` by `ButtonVariant`, `dialog` by
`Presentation`, `list` by `ListStyle`): rows for every variant (`.all`), then the variant's own (`.variant`), like
Flutter's per-button themes. Presets fill it; the neutral preset leaves it empty.

```rust
let mut theme = Theme::neutral(appearance, &row);
theme.styles.button = theme.styles.button.variant(ButtonVariant::Primary, |s| {
    s.part(ButtonPart::Surface, |s| s.rounded_full())
});
```

## What an app can change

| Piece | API | Example |
|---|---|---|
| Root box | GPUI `Styled` on the widget: padding, margin, flex and alignment, gap, size and min/max, borders, radius, background, shadow, opacity, text style | `Button::new("go").w(px(160.)).mt(px(8.))` |
| A part | `.part(<Widget>Part::X, \|s\| …)`: every visible piece is a variant of the widget's `pub enum <Widget>Part` | `.part(ButtonPart::Surface, \|s\| s.rounded_full().px(px(24.)))` |
| A part in a state | `.part_state(part, State::X, \|s\| …)` | `.part_state(ButtonPart::Surface, State::Hovered, \|s\| s.bg(gold))` |
| Motion | `.motion(\|m\| …)` on `pub struct <Widget>Motion`: one named `parallax::motion::Transition` (tween + curve, spring) per transition, defaulting to `theme.motion` | `.motion(\|m\| m.hover(Spring::SNAPPY))` |
| Content | slots: the app passes its own element wherever a widget shows content (trigger, item row, indicator, icon); custom painting is GPUI's `canvas` inside a slot | `Popover::trigger(my_button)` |
| Everything at once | the theme's tokens ([widgets-theme.md](widgets-theme.md)), including `theme.motion` for every widget's default transitions | `theme.motion.open = Spring::SNAPPY.into()` |

Reduce motion still applies to an override: widgets build their `Motion`s with `theme.motion.reduce_motion`, and
parallax-motion's reduce-motion table ([motion-values.md](motion-reduce.md)) decides; an app's
transition never bypasses it. Surfaces paint their `theme.material` role
([widgets-type-and-material.md](widgets-type-and-material.md)).

## Writing a widget to the contract

1. `pub enum <Widget>Part` naming each visible piece; store `parts: StyleSheet<<Widget>Part>`, a field for it in
   `ThemeStyles`, and
   `motion: Option<Customize<<Widget>Motion>>`; one `state_style::stylable!` call gives the widget `.part`,
   `.part_state` (its doc lists the states the widget sets) and `.motion`, the same signatures on every widget
   (`Customize` is `Fn`: a list or toast host applies one override to every row or toast).
2. While rendering, layer `theme.styles.<widget>.then(&self.parts)` first (with
   `StyleSheet::instance(root_part, &self.style)` between them when GPUI `Styled` lands on that part's element, so
   the sheet stays under it), collect the active `State`s and finish each part with
   [`part_style::apply_part`](../crates/widgets/src/part_style.rs) after the theme look and the instance style: it
   refines `parts.resolve(part, &states)` and adds the states GPUI applies while painting (hover, press, keyboard
   focus: `Pointer::{Hover, Press, FocusVisible}`), each row the theme's look with the app's style over it
   (`ring_and_press` is the usual pair). `apply_pointer` alone puts one part's paint-time row on another element (a
   row's ring on its outer box). Two style sets layer with `StyleSheet::then` (a list's styles, then a row's own);
   `StyleSheet::forward` carries one part's rows onto a widget that draws it (a calendar day as a `Button`, which
   layers the theme's button sheet under them).
3. `pub struct <Widget>Motion` with one `pub` field per transition, `from_theme(&theme.motion)` and a builder method
   per field; apply `motion` on top of `from_theme` each render.

4. Disabled, busy and other modes are one enum derived in one place (`Button`'s `Activity`), mapped to a `State`.
5. Tests, as table rows: (a) a root style, (b) a part style, (c) a part × state style (outside its state it does
   nothing) and (d) a motion override each take effect, read from layout or from frames the motion asks for
   (`button::tests::root_part_and_state_styles_take_effect_in_the_shared_order`, `a_motion_override_takes_effect`);
   (e) a theme-sheet row takes effect and the app's row beats it
   (`a_theme_sheet_row_takes_effect_and_an_app_row_beats_it`, with `test_support::redraw_with_sheet`).
6. Docs: the widget's `docs/widgets-*.md` lists its parts, the states it sets and its motion fields in a short table,
   and links here.

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
