# Widget harness

Dev-only desktop app ([crates/widget-harness](../crates/widget-harness)) where the owner judges a generic widget
by eye: the widget on a blueprint canvas, measuring tools, a motion timeline and notes. Linux desktop for now.

Run: `cargo run -p widget-harness` (flags: `--report` runs every scripted motion's alignment report and prints it,
`--script NAME --frame F` opens a replay at a frame, `--shot` sends a note at start).

- **Clock.** The elastic slider ([elastic.rs](../crates/widgets/src/slider/elastic.rs)) is a pure model advanced in
  fixed 0.25 ms steps to a clock time; the harness records its inputs and replays them at any time, so it can scrub
  quarter frames and graph every part. No GPUI change.
- **Parts.** `ElasticSlider::on_parts` reports every drawn rectangle in device pixels, exactly as GPUI rasterizes it
  (GPUI rounds each quad edge to a device pixel, so the slider places every edge on whole pixels and centres parts
  with even sizes). [timeline.rs](../crates/widget-harness/src/timeline.rs) `check` holds the alignment rules.
- **Pixels.** The Wayland window has no readback, so [twin.rs](../crates/widget-harness/src/twin.rs) renders the
  same view through the wgpu headless renderer for the loupe and `shot.png`.
- **Notes** land in `drafts/harness-notes/<widget>/<timestamp>/` (`notes.json`, `shot.png`); the marks on the canvas
  persist in `drafts/harness-notes/<widget>/canvas.json`.
- **Pages.** Every widget is a subject: one file in [subjects/](../crates/widget-harness/src/subjects/) and one
  line in its registry table ([subjects/mod.rs](../crates/widget-harness/src/subjects/mod.rs); how to add one:
  [subject.rs](../crates/widget-harness/src/subject.rs)). The picker (side panel; G cycles) lists them, then the
  glass page; `--<widget>` (e.g. `--switch`) or `--glass` opens on one. Digits run the subject's scripted motions; X
  disables it; its variants, if any, sit under the picker. Recordings, replay, the timeline, justify and the report
  run the same for every subject.
- **Review** (`--review`): the owner walks every registered widget (← → or Previous / Next), approves (A) or
  declines (X) it with a comment (Enter writes one), and the side panel lists each widget's state. Verdicts append
  to `drafts/harness-notes/verdicts.json` (widget, verdict, comment, timestamp, screenshot path); the latest per
  widget is its state; F ("Not approved only") walks just the widgets whose latest verdict is declined or pending. Slider, Switch
  and Glass are seeded as approved ([review.rs](../crates/widget-harness/src/review.rs)).
- **Numbers are fields.** Each elastic widget's sizes and feel are plain structs (`ElasticMetrics` / `ElasticTuning`,
  `SwitchMetrics` / `SwitchTuning`) derived from a base (`ElasticBase`, `SwitchBase`); the theme carries them
  (`theme.parts.elastic_slider`, `theme.parts.elastic_switch`) and an instance's `.metrics(..)` / `.tuning(..)` win.
  The justify panel shows a value set away from its derived default as "override (derived: X)"; the alignment
  rules still check it.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
