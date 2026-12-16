# Theming

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** every colour, size, corner and speed in your app lives in one plain value called the theme. Change the
value and the whole app changes, your own widgets included.

## The story

Every app starts with one blue button. A year later there are forty blues, nobody knows which is the real one, and
"can we have a dark mode?" is a month of work.

The cure is to never write "blue". Write "the main colour", and keep the answer to "which is that?" in one place.
Widgets don't know colours, they know *jobs*: the surface, the text on it, the thing you press, the thing that
deletes. A theme says who does each job.

Because it is only data, the same trick gives you light and dark, a dense desktop version, your brand, or a whole
[OS look](looks.md), without touching one widget. For the people using your app it means everything belongs together,
it follows their light or dark setting, and it grows with the text size they chose.

## Set one

Build a `Theme`, call `theme.set(cx)`, and every window redraws; read it with `cx.theme()`. Nothing picks one for you.

```rust
let mut theme = Theme::neutral(Appearance::Dark, &row);   // the one built-in preset
theme.colors.primary = rgb(0x2563eb).into();
theme.size.min_touch_target = px(40.);                    // a dense desktop app
theme.motion.open = Spring::SNAPPY.into();
theme.set(cx);
```

`Theme` and its groups are `#[non_exhaustive]`: start from a preset and assign fields.

| Group | Holds |
|---|---|
| `colors` | roles: background, surface, primary, secondary, danger, muted, accent, border, ring, overlay |
| `text` (`TextTokens`) | the type ramp: `display`, `title`, `body`, labels, captions; follows the OS text scale |
| `size`, `radius`, `shadow` | control sizes, touch target minimum, corner radii, elevations |
| `motion` | open, close, hover, toggle transitions; timed or spring; `reduce_motion` |
| `material` (`MaterialTokens`) | what each surface is made of: `Solid` or `Backdrop` ([Glass](glass.md)) |
| `parts` (`PartTokens`) | optional extras a look adds: ripple, press morph, rings, arrows; every number of the generic widgets (`elastic_slider`, `elastic_switch`, `containers`, `pickers`, …) and the icons (`icons`) ([restyle ours](widgets-hackable.md)) |
| `styles` | the theme sheet: part and state styles per widget |

## In your own widgets

Ask for jobs, never colours, and your widget follows every theme there will ever be
([make your own](make-a-widget.md)):

```rust
let theme = cx.theme();
div().bg(theme.colors.surface).text_color(theme.colors.surface_foreground)
    .rounded(theme.radius.full).h(theme.size.min_touch_target)
    .p(Space::Group.px(window, cx))      // spacing by role too: Inline, Tight, Related, Group, Section, Page
```

## Restyle one widget

A generic widget (`ElasticSwitch`, `ElasticCard`, …) is restyled by its numbers: `.metrics(..)` and `.tuning(..)` on
one instance, or its entry in `theme.parts` app-wide ([restyle ours](widgets-hackable.md)). The styled widgets the
OS [looks](looks.md) dress take style sheets instead.

Every styled widget has parts and states. `StyleSheet` rows layer in one fixed order: theme, theme sheet, your style on the
widget, your part styles, disabled last.

```rust
Button::new("go").part(ButtonPart::Surface, |style| style.rounded_full()).child("Go")

theme.styles.button = theme.styles.button.variant(ButtonVariant::Primary, |s| {
    s.part(ButtonPart::Surface, |s| s.rounded_full())   // every primary button
});
```

## Follow the OS light and dark setting

```rust
let row = parallax::platform::behaviour::current_behaviour()?;
self.sync = Some(Theme::sync_system_appearance(window, cx, move |appearance| Theme::neutral(appearance, &row)));
```

Keep the returned subscription while following; drop it for a fixed choice.

## A theme for one window

A window may have a theme of its own over the app's; widgets drawn in it read that one first. A web page of
[islands](islands.md) uses this so each island shows its own look.

```rust
theme.set_for_window(window.window_handle().window_id(), cx);   // this window only
Theme::clear_for_window(window_id, cx);                          // back to the app's theme
```

Reference: [theme](../docs/widgets-theme.md), [styling](../docs/widgets-styling.md),
[type and material](../docs/widgets-type-and-material.md), [parts](../docs/widgets-parts.md).

Next: [Looks](looks.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
