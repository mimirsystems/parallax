# Search bar

[search_bar.rs](../crates/widgets/src/search_bar.rs): Material 3's search bar input (Compose's `SearchBar` /
`DockedSearchBar` field, Flutter's `SearchBar` in `search_anchor.dart`), behaviour only: every look styles it through
the theme ([widgets-styling.md](widgets-styling.md)). No code copied. Overview: [widgets.md](widgets.md).

```rust
let field = cx.new(|cx| TextField::new("search", cx).placeholder("Search"));   // kept by the app, as any field
SearchBar::new("search-bar", &field)
    .accessibility_label("Search mail")
    .trailing(avatar)                                   // any elements, in order: clear, voice, avatar
    .on_submit(|query, window, cx| run(query))          // Enter, or the keyboard's search key
```

A pill holding a leading icon, the app's [`TextField`](widgets-text-field.md) and trailing elements. The query is typed
in that field: its placeholder is the bar's hint text, its events (`Change`, `Focus`, …) and `text()` are the app's to
read. The bar draws the field borderless and unfilled (rows layered under the field's own), so the pill is the only
box. The leading icon is a drawn magnifier (no icon font needed); a tap on it focuses the field, as a tap on Flutter's
bar does. `.leading(element)` replaces it (a back or menu button), and that element handles its own taps.

The bar writes into the app's field on every render, as [`Combobox`](widgets-select.md) does: its host parts (the
borderless, unfilled rows and the `Input` rows) and its search-box role and name. Nothing undoes them when the bar
goes away (no `Drop` side effects), so a field that leaves the bar keeps them. `on_submit` runs through a relay
subscribed to the field, kept per bar id and field: wrap one field in one bar, since a field in two bars calls
`on_submit` twice on one Enter (once per bar).

## Screen readers

The field's node is the search box (`Role::SearchInput`, WAI-ARIA `searchbox`), named by `accessibility_label`, else
by the field's own label; its placeholder is read as the hint. The magnifier is not a node.

| Parts (`SearchBarPart`) | States it sets | Motion |
|---|---|---|
| `Root` (also GPUI `Styled`), `Leading`, `Input` (forwarded to the field's `TextFieldPart::Field`), `Trailing` | none (`Input` takes the field's own: `Focused`, `FocusVisible`, `Disabled`, …) | the field's |

## Parity

| Feature | gpui-kit | Flutter | Compose / React Aria | Parallax |
|---|---|---|---|---|
| Pill with leading and trailing slots | input prefix and suffix | `leading`, `trailing` | `leadingIcon`, `trailingIcon` | present |
| Hint text | placeholder | `hintText` | `placeholder` | present (the field's) |
| Submit with the query | `PressEnter` | `onSubmitted` | `onSearch` | present |
| Tap on the bar focuses the field | — | `onTap` | expands | the magnifier only |
| Search box role | — | text field | `searchbox` (`useSearchField`) | present |
| Clear button, Escape clears | `cleanable` | app's trailing | `useSearchField` | app's trailing; Escape not bound |
| Suggestions view (`SearchAnchor`, expanded `SearchBar`) | — | `SearchAnchor` | `expanded` content | not done |
| Search landmark around the bar | — | — | `role="search"` | not done |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
