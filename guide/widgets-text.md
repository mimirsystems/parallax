# Text input

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`ElasticField` is a filled field with a floating label around the `text_field::TextField` editor. Make the editor
and its `ElasticFieldState` once (here with `use_keyed_state`). The editor uses the platform's keyboard and IME.

```rust demo=text_field
fn demo_text_field(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::prelude::*;
    use parallax::widgets::text_field::{TextField, elastic::{ElasticField, ElasticFieldState}};
    let name = window.use_keyed_state("name", cx, |_, cx| {
        let editor = cx.new(|cx| TextField::new("name", cx).placeholder("Ada"));
        ElasticFieldState::new(editor, cx)
    });
    ElasticField::new(&name).label("Name")
}
```

| Call | Does |
|---|---|
| `ElasticField::label(text)`, `.width(px)` | the floating label and the width (300 by default) |
| `.helper_slot(true)`, `state.set_helper(Some(text), cx)` | room for a helper line under the field, and its text |
| `state.set_error(Some(message), cx)` | an error that slides in over the helper |
| `.lead(Lead::Search)` | a magnifier that turns into a clear × |
| `.metrics(…)`, `.tuning(…)` | sizes and feel for this one, over `theme.parts.elastic_field` ([Hackable widgets](widgets-hackable.md)) |
| `TextField::placeholder(text)`, `.multi_line(min_rows, max_rows, submit_chord)` | on the editor: placeholder, rows |
| `.configuration(TextInputConfiguration { secure: true, ..Default::default() })` | on the editor: a password field |
| `editor.read(cx).text()` | the current text (the editor is `state.field`) |

React to edits with `cx.subscribe(&editor, …)` and `TextFieldEvent::{Change, Blur, …}`.

Reference: [docs/widgets-text-field.md](../docs/widgets-text-field.md). Selection:
[docs/text-selection.md](../docs/text-selection.md).

Next: [Select, combobox, menu](widgets-select.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
