# Spacing tokens

Containers pad and gap with six named steps, never raw pixels: `Space` and `SpaceTokens` in
[space.rs](../crates/widgets/src/space.rs), carried by the theme as `theme.space`.

```rust
use parallax::widgets::Space;

div().p(Space::Group.px(window, cx)).gap(Space::Group.next().px(window, cx))
```

## The scale

Each step is the next one over φ, anchored at the touch target: step = T / φⁿ, rounded to the u grid, from
`ElasticBase` (u = 2, T = 44, φ). Standard density:

| Step | Formula | px | For |
|---|---|---|---|
| `Inline` | T/φ⁵ | 4 | an icon and its label inside one control |
| `Tight` | T/φ⁴ | 6 | parts of one item: a title and its subtitle, a label and its field |
| `Related` | T/φ³ | 10 | items of one group: form rows, a bar's buttons |
| `Group` | T/φ² | 16 | padding inside a container (card, section body), between groups |
| `Section` | T/φ | 28 | between sections, between containers padded `Group` |
| `Page` | T | 44 | between a page's top-level regions |

- **Proximity by construction.** Each step is at least one u above the one below it (`SpaceTokens::derive`), so a
  container padded by a step and gapped by `step.next()` always keeps its inside tighter than its outside.
- **Whole device pixels.** `Space::px(window, cx)` rounds the step to the window's device pixels.

## Density

T moves by Flutter's `VisualDensity.baseSizeAdjustment`, 4 px per step, and the whole scale follows:

| Density | T | Steps |
|---|---|---|
| `Standard` (touch) | 44 | 4, 6, 10, 16, 28, 44 |
| `Comfortable` | 40 | 4, 6, 10, 16, 24, 40 |
| `Compact` (fine pointer) | 36 | 4, 6, 8, 14, 22, 36 |

The density is chosen once per device, at start, from the behaviour row's `primary_input`
([behaviour.md](behaviour.md)), which `device_behaviour()` fills from the device, once, where the app builds its
theme (`parallax::app` calls it for its window): a touch screen on Windows or
Linux, a coarse primary pointer on the web → `Touch`, so a touch laptop gets `Standard`; the table's value holds
where nothing is probed. `Theme::neutral` derives `theme.space` from it. Nothing re-derives it on a pointer switch, so
a hybrid laptop never reflows when the user moves from touch to mouse (owner decision, 2026-12-08). An app picks
for itself with `Theme::neutral(appearance, &Behaviour { primary_input: PrimaryInput::FinePointer, ..row })`.
Known limits: a pen-only Windows digitizer reports no touches and stays `Compact`. (A browser counts any pointer,
`any-pointer: coarse`, so a touch laptop gets touch's room on the web as natively.)

## Overriding

Precedence: an element's own `.p(…)` / `.gap(…)` > `theme.space` > the derived default. Pick another density with
`theme.space = SpaceTokens::derive(&ElasticBase::DEFAULT, VisualDensity::Comfortable)`, or set one field
(`theme.space.group = px(20.)`), then `theme.set(cx)`. Sources: Flutter's `VisualDensity` (ledger:
[PORTED.md](../third_party/flutter/PORTED.md)); the φ scale is Parallax's own. See it:
`cargo run -p widgets -- --page type-space`.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
