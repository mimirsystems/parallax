# Type ramp and material roles

Two theme groups every widget reads by role, never by value: `theme.text` (the type ramp,
[theme_text.rs](../crates/widgets/src/theme_text.rs)) and `theme.material` (what each surface is made of,
[theme_tokens.rs](../crates/widgets/src/theme_tokens.rs)). A look (a preset) fills the roles once for every widget.
Overview: [widgets-theme.md](widgets-theme.md).

## Typography

`TextTokens` is a font family with fallbacks and one `TypeStyle` (size, weight, line height as a multiple of the
size) per role, the shape of Flutter's `TextTheme`. Widgets set a role with the `Typeset` trait's `typeset(role,
scale)` (on every `Styled`, public for an app's rich text), which multiplies the size by the OS text scale
(`App::text_scale_factor`), so every widget follows it. The family and
fallbacks go on the window's [`Root`](../crates/widgets/src/root.rs) and are inherited; `None` keeps GPUI's.
A family the text system can neither resolve nor fall back from (GPUI panics then; a browser has only the fonts the
app loaded, so `.SystemUIFont` or "Segoe UI Variable" never resolve there) is swapped by `Root` for the first of the
theme's fallbacks the text system has, else its first family (`TextTokens::usable_family`, table-tested). GPUI's own
last-resort list is mirrored there: re-check it at every upstream sync.

| Role | Neutral | Read by |
|---|---|---|
| `display` | 34 bold, 1.2 | app bar large title |
| `title` | 17 semibold, 1.2 | app bar toolbar title, dialog title |
| `body` | 14, GPUI's 1.618 | dialog body, list row title and value, menu, toast, calendar header, select help text |
| `body_small` | 13, 1.618 | list subtitle and section header, select option description, text field helper text |
| `label_large`, `label`, `label_small` | 16, 14, 13, 1.0 | controls by `ControlSize` (`text.control(size)`): buttons, fields, select triggers, tabs, segments, toggles' labels, tooltips (small), calendar days |
| `caption` | 12, 1.2 | tab bar item labels |
| `caption_small` | 11, 1.0 | badge counts, tab bar badges |
| `h1`, `h2`, `h3` | 28, 24, 20 bold; 36, 30, 26 px lines | `Heading::h1..h3` (Radix Themes' steps over its 14 px text, scaled by the body: `TextTokens::headings`) |
| `mono` | 13, the body's line | `Text::mono` (Radix's code size, 0.95 × 0.95: `TextTokens::code`), in the first of `mono_families` the window has |

`with_ramp` derives the headings and `mono` from its body row. `measure` (65 ch) and `paragraph_gap` (1.25 em) set
`Prose`. The semantic text elements: [widgets-typography.md](widgets-typography.md).

Control labels keep a line exactly their size so the control's height places them. To add a role: a field, a neutral
value, the widgets that read it in this table.

## Material roles

`MaterialTokens` holds one `Material` per surface role; widgets paint their role with `MaterialExt::material(m)`, public so an app's own surface wears one too (`div().material(cx.theme().material.bar)`).
`Material::Solid(colour)` paints a background. `Material::Backdrop(BackdropMaterial)` paints GPUI's `Style.backdrop`
([material.md](material.md)): glass or frost from what is behind it, as much as the window's material tier draws.
The Solid tier (a renderer without backdrops, reduced transparency, the app's cap) draws its `fallback` colour.
`fill()` is the colour at the plainest (a solid's, a backdrop's fallback); `background()` is what the widget paints
under its own tints (none for a backdrop: an app bar's scrolled-under tint fades in over the glass).

The neutral preset (`MaterialTokens::frosted`, owner decision) gives each raised surface and bar the house finish,
`Material::frosted(colour)`: `BackdropMaterial::glass()` with its milk tinted toward the role's colour and that colour
as the fallback, so it looks exactly like `MaterialTokens::solid` where no backdrop is drawn (the Solid tier). The scrim and
control thumbs stay solid. A part's material can change per state like any style (a thumb turning to glass while
pressed: `.part_state(SliderPart::Thumb, State::Pressed, |s| s.backdrop(BackdropMaterial::clear()))`).

| Role | Painted by | Neutral (`frosted`: glass over, falling back to) |
|---|---|---|
| `surface` | centred dialog | `colors.surface` |
| `scrim` | the dimmed layer behind a modal | `colors.overlay` (solid) |
| `bar` | app bar at rest (it tints over it while content scrolls under), tab bar | `colors.background` |
| `sheet` | a dialog presented from an edge | `colors.surface` |
| `menu` | menus, select and combobox lists | `colors.surface` |
| `popover` | popovers (and the date picker's popup) | `colors.surface` |
| `tooltip` | tooltips | `colors.surface` |
| `toast` | a neutral toast (a status toast paints its status colour) | `colors.foreground` |
| `sidebar` | apps and looks (no widget draws a sidebar yet) | `colors.background` |
| `control` | slider thumb, segmented control thumb | `colors.background` (solid) |

To add a role: a field, its rows in `solid` and `frosted`, the widgets that paint it here.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
