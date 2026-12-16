# Hackable widgets

The generic (elastic) widgets are a brand baseline: a design you can restyle to the last pixel without forking. Each
lives in an `elastic.rs` beside its themed widget (the [`ElasticSlider`](../crates/widgets/src/slider/elastic.rs) and
[`ElasticSwitch`](../crates/widgets/src/switch/elastic.rs) first, examples below use them); apps reach them through
[`generic`](widgets-generic.md). The OS looks keep the themed widgets (`Slider`, `Switch`, …).

## The rule

- **Every number is a named field.** A size, a time, a spring, a contrast: no literal hides in a draw function.
- **Every default is derived.** Defaults come from a few base numbers, each with a reason in its doc comment:
  grid unit `u` (2 px, even, so half of any multiple is a whole pixel), touch target `T` (44), the golden ratio
  `phi` and `sqrt(2)` (proportions, line height), and each spring as a damping ratio and a settling time
  (`settle_zeta` 1, `settle_time` 0.3 s; `stretch_zeta` 0.7, `stretch_time` 0.2 s).
- **Change a base and everything follows.** Derive again and every size re-derives; the structural rules hold for
  any values: ends flush, one centre line, equal insets, even sizes on whole device pixels.

| Layer | Type (slider / switch) | Holds |
|---|---|---|
| Base | `ElasticBase` / `SwitchBase` | the numbers above, plus fonts, `stretch_max`, `squash`, `fade_time`, `exit`, `contrast` |
| Metrics | `ElasticMetrics` / `SwitchMetrics` | sizes in logical px: `track`, `thumb`, `bubble`, `area`; `track_h`, `track_w`, `inset`, `press_w`, `ring_w` |
| Tuning | `ElasticTuning` / `SwitchTuning` | the feel: `settle`, `stretch_spring`, `stretch_max`, `stretch_speed`, `release_squash`, `detail`, `slop` |

`Metrics::derive(base)` and `Tuning::derive(&metrics)` are the only places defaults are computed. Each field's doc
comment gives its formula (`track_h = even(T/phi) = 28`); the `geometry` table in the same file lists every
alignment rule with its reason.

## Precedence: instance, then theme, then derived

```rust
// 1. App-wide, in the theme (default: the derived design).
let m = SwitchMetrics::derive(SwitchBase { target: 48., ..SwitchBase::DEFAULT });
theme.parts.elastic_switch = ElasticSwitchTokens { metrics: m, tuning: SwitchTuning::derive(&m) };
theme.set(cx);

// 2. One instance: wins over the theme.
ElasticSwitch::new(&state).label("Wi-Fi")
    .metrics(SwitchMetrics { track_h: 32., ..m })
    .tuning(SwitchTuning { stretch_max: 0.2, ..SwitchTuning::derive(&m) })
```

The slider is the same with `theme.parts.elastic_slider` (`ElasticSliderTokens`) and `ElasticSlider::metrics(..)` /
`.tuning(..)`. Setting one field by hand keeps the rest derived from the old base; to move every dependent number,
change the base and derive. Colours come from the theme's colour tokens ([widgets-theme.md](widgets-theme.md)).

## Worked examples

- **Bigger touch target.** `SwitchBase { target: 56., ..DEFAULT }`: the row is 56 high, the track
  `even(56/phi) = 34`, its width `even(34*phi) = 56`, the knob and its travel follow, the inset stays `u`.
- **Calmer slider.** `ElasticBase { settle_time: 0.45, stretch_max: 0.06, ..DEFAULT }`, then `ElasticMetrics::derive`
  and `ElasticTuning::derive(&m)`: slower return, less stretch, same geometry.
- **Denser.** `u: 4.` doubles every grid-derived gap and thickness (`track = 3u`).

## Check it in the harness

The [widget harness](widget-harness.md) shows each widget on a blueprint canvas with the alignment rules checked live.
Its justify panel marks any field set away from `derive(base)` as "override (derived: X)", and the report still runs
every rule on your numbers: a value that breaks flush ends or a whole pixel shows up there, not in a screenshot.

Add a hackable widget: every number a field of a base, metrics or tuning struct with a derived default and a doc
comment; tokens in `theme.parts`; instance setters that win; a harness page ([widget-harness.md](widget-harness.md)).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
