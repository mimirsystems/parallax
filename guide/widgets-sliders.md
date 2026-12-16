# Sliders and progress

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`ElasticSlider` keeps its value, 0 to 100 in steps of 1, in an `ElasticSliderState` entity; read it with
`state.read(cx).value()` or hear `SliderEvent`s with `cx.subscribe`. Drag past an end and the knob stretches back.

```rust demo=slider
fn demo_slider(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let volume = window.use_keyed_state("volume", cx, |_, cx| ElasticSliderState::new(40., cx));
    ElasticSlider::new(&volume).label("Volume")
}
```

`ElasticProgress` is a bar (`::bar(&state, width)`) or a ring (`::ring(&state)`) over a `Live<ProgressModel>`
holding a fraction from 0 to 1. Give it a new reading with
`state.update(cx, |p, cx| p.input(ProgressInput::Set(0.8), cx))`: the shown value glides to it.

```rust demo=progress
fn demo_progress(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::{feedback::Live, progress::elastic::{ElasticProgress, ProgressModel}};
    let upload = window.use_keyed_state("upload", cx, |_, _| Live::new(|t| ProgressModel::new(0.6, t)));
    div().flex().items_center().gap_4()
        .child(ElasticProgress::bar(&upload, 240.).label("Upload"))
        .child(ElasticProgress::ring(&upload).label("Upload"))
}
```

`ElasticSpinner` is an arc that turns, over a `Live<SpinnerModel>`. When the work is done,
`p.input(SpinnerInput::Done(true), cx)` turns the arc into a tick; `Done(false)` makes it busy again.

```rust demo=spinner
fn demo_spinner(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::{feedback::Live, spinner::elastic::{ElasticSpinner, SpinnerModel}};
    let busy = window.use_keyed_state("busy", cx, |_, _| Live::new(SpinnerModel::new));
    let done = window.use_keyed_state("done", cx, |_, _| Live::new(|t| SpinnerModel::at(true, t)));
    div().flex().items_center().gap_4()
        .child(ElasticSpinner::new(&busy).label("Loading"))
        .child(ElasticSpinner::new(&done).label("Loaded"))
}
```

Each takes `.label(text)` (the screen reader's name), `.metrics(…)` and `.tuning(…)` over `theme.parts.elastic_slider`
(`_progress`, `_spinner`) ([Hackable widgets](widgets-hackable.md)). The OS looks keep `Slider`, `ProgressBar` and
`Spinner`. Also in the family: `Skeleton` and `SkeletonGroup` (loading placeholders) and `Badge`
([widgets-feedback.md](../docs/widgets-feedback.md)).

Reference: [docs/widgets-slider.md](../docs/widgets-slider.md).

Next: [Text input](widgets-text.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
