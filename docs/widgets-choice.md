# Choice widgets

The generic checkbox, radio group, segmented control, button group, split button and spin button. Each is the
[elastic switch](../crates/widgets/src/switch/elastic.rs)'s template: a pure motion model advanced by a fixed-step clock,
a pure parts function in device pixels, a geometry table (value, formula, cited reason per row) and metrics and tuning
structs derived from one base, carried in `theme.parts.elastic_*`.

- Shared code: [choice_kit.rs](../crates/widgets/src/choice_kit.rs) (`ChoiceBase`, the `Motion` trait, `ChoiceState`,
  pointer wiring, drawing helpers) and [icons/choice.rs](../crates/widgets/src/icons/choice.rs) (tick and dash on one
  skeleton, chevron, plus and minus as point lists).
- Widgets: `checkbox/elastic.rs`, `radio/elastic.rs`, `segmented/elastic.rs`, `button_group/elastic.rs`,
  `split_button/elastic.rs`, `spin_button/elastic.rs`. The old widgets and the OS looks are untouched.
- Harness: one generic subject ([choice_subject.rs](../crates/widget-harness/src/choice_subject.rs)) and one file per
  widget in `crates/widget-harness/src/subjects/`; `--checkbox`, `--radio`, `--segmented`, `--button_group`,
  `--split_button`, `--spin_button` open its page.
- To add a choice widget: a model implementing `Motion`, a parts function, a geometry table, then a `Spec`.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
