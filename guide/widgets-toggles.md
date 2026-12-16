# Toggles

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The generic toggles take your value and give back the user's change, as Flutter's `value` + `onChanged`: pass the
value each render, store the change in the closure. The widget keeps its motion itself, keyed by the id.

```rust demo=controlled
fn demo_controlled(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::generic::{Button, RadioGroup, Select, Slider, Switch, TextField};
    #[derive(Clone)]
    struct Prefs { name: SharedString, theme: Option<usize>, wifi: bool, volume: f32, size: Option<usize> }
    let fresh = || Prefs { name: "Ada".into(), theme: None, wifi: true, volume: 40., size: Some(1) };
    let prefs = window.use_keyed_state("prefs", cx, move |_, _| fresh());
    let Prefs { name, theme, wifi, volume, size } = prefs.read(cx).clone();
    div().flex().flex_col().gap_2()
        // The app keeps the name to 12 characters: a longer edit springs back to what it stored.
        .child(TextField::new("name", name).label("Name").on_change(
            window.listener_for(&prefs, |p, text: &SharedString, _, cx| {
                p.name = text.chars().take(12).collect::<String>().into(); cx.notify() })))
        .child(Select::new("theme", theme, ["Light", "Dark", "System"]).label("Theme").placeholder("Pick one")
            .on_change(window.listener_for(&prefs, |p, i: &Option<usize>, _, cx| { p.theme = *i; cx.notify() })))
        .child(Switch::new("wifi", wifi).label("Wi-Fi").on_change(
            window.listener_for(&prefs, |p, on: &bool, _, cx| { p.wifi = *on; cx.notify() })))
        .child(Slider::new("volume", volume).label("Volume").on_change(
            window.listener_for(&prefs, |p, v: &f32, _, cx| { p.volume = *v; cx.notify() })))
        .child(RadioGroup::new("size", size, ["Small", "Medium", "Large"]).on_change(
            window.listener_for(&prefs, |p, i: &usize, _, cx| { p.size = Some(*i); cx.notify() })))
        .child(Button::new("reset", "Reset").on_click(
            window.listener_for(&prefs, move |p, _, _, cx| { *p = fresh(); cx.notify() })))
}
```

The builders live in `widgets::generic` (`Switch`, `Slider`, `Checkbox`, `RadioGroup`, `Segmented`, `SpinButton`,
`Button`, `TextField`, `Select`, `Combobox`, `Tabs`, `TabBar`, `Menu`, `ButtonGroup`, `Carousel`, `DatePicker`);
import them by name, so they win over the prelude's OS-look `Switch`, `Button`, `TextField` and `Select`. A change the
app does not store springs back; a value the app changes animates there. Reset above shows it, and so does the name:
the app keeps 12 characters, so a 13th springs back (after the IME commits, if one is composing).

For programmatic control or harness recording, use the elastic widgets under them, `ElasticSwitch`,
`ElasticCheckbox` and `ElasticRadioGroup`. Each draws over a state entity that holds the value and its motion: make
it once (a view field or `window.use_keyed_state`) and pass it in.

```rust demo=switch
fn demo_switch(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let wifi = window.use_keyed_state("wifi", cx, |_, cx| ElasticSwitchState::new(true, cx));
    ElasticSwitch::new(&wifi).label("Wi-Fi")
}
```

```rust demo=checkbox
fn demo_checkbox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::checkbox::elastic::{Check, CheckboxState, ElasticCheckbox};
    let files = window.use_keyed_state("files", cx, |_, cx| CheckboxState::checkbox(Check::Mixed, cx));
    ElasticCheckbox::new(&files).label("All files")
}
```

The checkbox holds a `Check`: `Off`, `On` or `Mixed` (the dash); a click on `Mixed` makes it `On`.
`CheckboxState` here is `checkbox::elastic::CheckboxState`, not the old widget's enum of the same name.

```rust demo=radio
fn demo_radio(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::radio::elastic::{ElasticRadioGroup, RadioState};
    let size = window.use_keyed_state("size", cx, |_, cx| RadioState::radio(3, Some(1), cx));
    ElasticRadioGroup::new(&size, vec!["Small".into(), "Medium".into(), "Large".into()])
}
```

The radio group holds the chosen index (`Option<usize>`); arrow keys move it.

| Call | Does |
|---|---|
| `state.read(cx).on()` (switch), `state.read(cx).value()` (checkbox, radio) | the current value |
| `cx.subscribe(&state, …)` | hear changes: `SwitchChanged(bool)`, or `choice_kit::Changed(value)` |
| `.label(text)` (switch, checkbox), `.width(px)` | the label and the row's width (300 by default) |
| `state.disabled = true` | disabled: no input, muted colours |
| `.metrics(…)`, `.tuning(…)` | sizes and feel for this one, over `theme.parts.elastic_switch` (`_checkbox`, `_radio`) ([Hackable widgets](widgets-hackable.md)) |

The OS looks keep the old `Switch`, `Checkbox` and `RadioGroup`.

Reference: [docs/widgets-toggles.md](../docs/widgets-toggles.md), [docs/widgets-choice.md](../docs/widgets-choice.md).

Next: [Sliders and progress](widgets-sliders.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
