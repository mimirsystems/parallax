# Select, combobox, menu

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

`ElasticSelect` is the generic dropdown: a field that grows into its list. Its `ElasticSelectState` wraps a
`SelectState` (items plus the chosen index), which keeps the behaviour: arrows, Home/End and letters move; Enter
chooses.

```rust demo=select
fn demo_select(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*, widgets::select::elastic::{ElasticSelect, ElasticSelectState}};
    let fruit = window.use_keyed_state("fruit", cx, |_, cx| {
        let items = ["Apple", "Banana", "Cherry"].map(SelectItem::new);
        let select = cx.new(|cx| SelectState::new(items.to_vec(), Some(1), cx));
        ElasticSelectState::new(select, cx)
    });
    // The list opens below the field, so the field sits at the top.
    div().h_full().child(ElasticSelect::new(&fruit).label("Fruit").placeholder("Pick a fruit").width(300.))
}
```

`SelectItem::new(label)` also takes `.disabled(…)`. Subscribe to the `SelectState` for `SelectEvent::Change`;
`set_error(…)` on the elastic state shows an error line. Sizes and feel come from `theme.parts.elastic_select`;
`.metrics(…)` and `.tuning(…)` override them for one select.

`ElasticCombobox` is a select you can type into; typing filters the list. Its state wraps a `ComboboxState`, which
sends `ComboboxEvent::Change` and `ComboboxEvent::Query`.

```rust demo=combobox
fn demo_combobox(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*, widgets::combobox::elastic::{ElasticCombobox, ElasticComboboxState}};
    let language = window.use_keyed_state("language", cx, |window, cx| {
        let items = ["Rust", "Ruby", "Python", "Swift"].map(SelectItem::new);
        let combo = cx.new(|cx| {
            ComboboxState::new(
                items.to_vec(),
                None,
                |cx| text_field::TextField::new("language-field", cx).placeholder("Type to filter"),
                window,
                cx,
            )
        });
        ElasticComboboxState::new(combo, cx)
    });
    div().h_full().child(ElasticCombobox::new(&language).label("Language").width(300.))
}
```

The generic menu is an overlay widget: an `OverlayState` of `OverlayKind::Menu`, drawn by `ElasticOverlay`. A
trigger opens a surface of rows, and one highlight travels between them. The rows are the state's `content.items`
(as many as `MenuMetrics::items`); subscribe to the state for `OverlayEvent::Chosen(i)` and `OverlayEvent::Opened(…)`.
Sizes and feel come from `theme.parts.menu`.

```rust demo=menu
fn demo_menu(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let menu = window.use_keyed_state("accent", cx, |_, cx| OverlayState::new(OverlayKind::Menu, cx));
    ElasticOverlay::new(&menu).label("Accent")
}
```

The OS looks keep `Select`, `Combobox`, `DropdownMenu` (shortcut hints, danger rows, submenus) and `ContextMenu`;
those open in `Root` ([Widgets](widgets.md)).

A long press on a `ContextMenu`'s element lifts it into a preview over a blurred, dimmed window, with the menu
under it (iOS's Haptic Touch). A menu's `.accessibility_label(…)` and other shared setters come from the `MenuBuilder`
trait, which `parallax::prelude::*` brings (importing names one by one, add `MenuBuilder as _`). A right click opens the plain menu at the pointer unless `.preview_on(PreviewOn::
TouchAndMouse)` says otherwise, as here; `.preview(|window, cx| …)` draws another preview.

```rust demo=context_menu
fn demo_context_menu(_window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::{ContextMenu, MenuItem, PreviewOn}};
    let colors = cx.theme().colors;
    let photo = div().size(px(120.)).rounded(px(12.)).bg(colors.primary).flex().items_center().justify_center()
        .text_color(colors.primary_foreground).child("Photo");
    div().size_full().flex().justify_center().pt(px(40.)).child(
        ContextMenu::new("photo").accessibility_label("Photo").preview_on(PreviewOn::TouchAndMouse).child(photo)
            .items([MenuItem::new("Copy"), MenuItem::new("Share"), MenuItem::separator(), MenuItem::new("Delete").danger()]),
    )
}
```

Reference: [select](../docs/widgets-select.md), [menu](../docs/widgets-menu.md),
[elastic overlays](../docs/widgets-elastic-overlays.md).

Next: [Overlays](widgets-overlays.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
