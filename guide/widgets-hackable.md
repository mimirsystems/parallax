# Restyle ours

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** every size, speed and stretch of our widgets is a named number you can change. Change one, or change the
few they all come from and the rest follows. You never copy a widget's code to change it.

## The story

The usual widget library gives you a colour and three sizes. The day your designer wants the knob two pixels bigger,
you copy the whole widget into your app, and from then on every fix we make passes you by.

We turned it around. The widgets hold no fixed numbers at all. A knob's size comes from the track's, the track's from
the touch target, the touch target from the size of a fingertip. So there are two ways in. Say "this knob is 32" and
only the knob moves. Or say "fingers here are bigger" and the track, knob, travel and spacing all work themselves out,
still centred and still on whole pixels.

When no number gets you there, the widget you want isn't ours: [make your own](make-a-widget.md).

## How the numbers hang together

Every generic widget works the same way; this page uses the slider (`ElasticSlider`) and switch (`ElasticSwitch`) as
the example. The OS looks keep `Slider` and `Switch`.

- **Every number is a named field**: sizes, times, springs, contrast.
- **Every default is derived** from a few base numbers: the grid unit `u` (2 px), the touch target (44), the golden
  ratio, and each spring's damping ratio and settling time.
- **Change a base and everything follows**: derive again; ends stay flush, parts centred, sizes on whole pixels.

| Layer | Slider / switch | Holds |
|---|---|---|
| Base | `ElasticBase` / `SwitchBase` | `u`, `target`, `phi`, `font`, `settle_zeta`, `settle_time`, `stretch_max`, `squash` |
| Metrics | `ElasticMetrics` / `SwitchMetrics` | sizes in px: `track`, `thumb`, `bubble` / `track_h`, `track_w`, `inset`, `press_w` |
| Tuning | `ElasticTuning` / `SwitchTuning` | the feel: `settle`, `stretch_spring`, `stretch_speed`, `release_squash`; the switch's `slop` |

## Precedence: instance, then theme, then derived

```rust
// App-wide, in the theme.
let m = SwitchMetrics::derive(SwitchBase { target: 48., ..SwitchBase::DEFAULT });
theme.parts.elastic_switch = ElasticSwitchTokens { metrics: m, tuning: SwitchTuning::derive(&m) };
theme.set(cx);

// One instance wins over the theme.
ElasticSwitch::new(&state).metrics(SwitchMetrics { track_h: 32., ..m })
    .tuning(SwitchTuning { stretch_max: 0.2, ..SwitchTuning::derive(&m) })
```

The slider is the same: `theme.parts.elastic_slider`, `ElasticSlider::metrics(..)` and `.tuning(..)`. Setting one
field moves one number; changing the base moves every number that hangs off it.

The other generic widgets follow the pattern with their own types: `theme.parts.elastic_button`,
`theme.parts.elastic_checkbox` and the like; `theme.parts.containers.card`, `.list`, `.avatar` and the other
containers (`CardMetrics`, `CardTuning`, …); `theme.parts.pickers.calendar`, `.field`, `.date_picker` and `.colour`
for the pickers, whose shared element `pickers::Picker` takes `.metrics(..)` and `.tuning(..)`.

## Try it

- Taller target: `target: 56.` makes the switch row 56 high, its track 34 by 56, the knob and travel follow.
- Calmer slider: `settle_time: 0.45, stretch_max: 0.06` on `ElasticBase`, then derive metrics and tuning.
- The dev [widget harness](../docs/widget-harness.md) shows every field and marks an override as
  "override (derived: X)", and still checks the alignment rules on your numbers.

Reference: [hackable widgets](../docs/hackable-widgets.md), [theme](../docs/widgets-theme.md).

Next: [Theming](theming.md). Up: [Make your own widget](make-a-widget.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
