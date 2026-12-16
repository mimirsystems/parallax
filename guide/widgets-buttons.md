# Buttons

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`ElasticButton`: a label, an icon and a label, or an icon only, over an `ElasticButtonState`. A click emits
`ButtonClicked` from the state; its phase (`Idle`, `Loading`, `Done`) turns the icon into a spinner, then a tick.

```rust demo=button
fn demo_button(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::button::elastic::{ButtonClicked, ElasticButton, ElasticButtonState, Icon, Phase};
    let save = window.use_keyed_state("save", cx, |_, cx| {
        cx.subscribe_self(|save: &mut ElasticButtonState, _: &ButtonClicked, cx| {
            let next = if save.phase() == Phase::Done { Phase::Idle } else { Phase::Done };
            save.set_phase(next, cx);
        }).detach();
        ElasticButtonState::new(Icon::ArrowUp, cx)
    });
    ElasticButton::new(&save, "Save").phase_labels("Saving", "Saved").icon(Icon::ArrowUp)
}
```

## Variants and states

```rust demo=button_variants
fn demo_button_variants(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::button::elastic::{ElasticButton, ElasticButtonState, Icon, Variant};
    let off = window.use_keyed_state("off", cx, |_, cx| {
        let mut state = ElasticButtonState::new(Icon::Plus, cx);
        state.disabled = true;
        state
    });
    let mut state = |key: &'static str| window.use_keyed_state(key, cx, |_, cx| ElasticButtonState::new(Icon::Plus, cx));
    div().flex().flex_wrap().items_center().gap_2()
        .child(ElasticButton::new(&state("primary"), "Primary").variant(Variant::Primary))
        .child(ElasticButton::new(&state("secondary"), "Secondary").variant(Variant::Secondary).icon(Icon::Plus))
        .child(ElasticButton::new(&state("ghost"), "Ghost").variant(Variant::Ghost))
        .child(ElasticButton::new(&state("next"), "Next").trailing_icon(Icon::ArrowRight))
        .child(ElasticButton::new(&state("add"), "Add").icon_only(Icon::Plus))
        .child(ElasticButton::new(&state("info"), "Info").variant(Variant::Ghost).icon_only_named("info"))
        .child(ElasticButton::new(&off, "Disabled"))
}
```

| Call | Does |
|---|---|
| `.variant(Variant::…)` | `Primary` (filled), `Secondary` (tonal), `Ghost` (no fill until hovered) |
| `.icon(Icon::…)`, `.trailing_icon(…)`, `.icon_only(…)` | the morphing icon before or after the label, or alone |
| `.icon_only_named("info")` | a [parallax-icons](../crates/icons) icon alone |
| `.phase_labels(loading, done)`, `state.set_phase(Phase::…, cx)` | the work phase and its labels |
| `state.disabled = true` | disabled: no input, muted colours |
| `.metrics(…)`, `.tuning(…)` | sizes and feel for this one, over `theme.parts.elastic_button` ([Hackable widgets](widgets-hackable.md)) |

The OS looks keep the old `Button` (`ButtonVariant`, `.on_click`).

Reference: [docs/widgets-button.md](../docs/widgets-button.md).

Next: [Toggles](widgets-toggles.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
