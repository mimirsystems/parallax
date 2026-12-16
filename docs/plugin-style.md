# parallax-style: CSS and Tailwind ideas on GPUI

[parallax-style](../plugins/style) is a plugin crate on the facade: CSS transitions, Tailwind variants, shared-element
morphs, stagger, keyframes and scroll timelines, mapped one to one onto parallax-motion. This page covers transitions and
variants; [plugin-style-motion.md](plugin-style-motion.md) covers morphs and choreography.

[aliases.rs](../plugins/style/src/aliases.rs) holds Tailwind's tokens and named animations (ledger
[third_party/tailwindcss](../third_party/tailwindcss/PORTED.md)): `EASE_OUT`, `DURATION_200`, tailwindcss-animate's
`.animate_in(REST.fade(0).zoom(95).top(Shift::Spacing(2.)))` / `.animate_out(..)`, `.animate_loop(&PULSE)` (`PING`,
`BOUNCE`) and `svg().animate_spin(id)`.

## Transitions: CSS `transition` for any element

[transition.rs](../plugins/style/src/transition.rs). Write end states; changes to the chosen properties animate.
CSS `transition: background-color 150ms ease-out, opacity 150ms` / Tailwind `transition-colors duration-150` become:

```rust
use parallax_style::transition::{Props, TransitionExt};
div().id("card").bg(if on { blue } else { grey }).opacity(if on { 1. } else { 0.6 })
    .scale_xy(if pressed { 0.95 } else { 1. }, if pressed { 0.95 } else { 1. })   // Tailwind scale-95 (GPUI)
    .transition(Props::COLORS | Props::OPACITY | Props::SCALE, Spring::SNAPPY)   // or Timing::new(ms(300), ..)
    .transition_delay(Duration::from_millis(50))                  // transition-delay (timed runs)
    .starting_style(|s| s.opacity(0.).translate_y(px(8.)))        // @starting-style / Framer `initial`
```

`Props` mirrors Tailwind's groups: `COLORS` (background, text, border colour), `OPACITY`, `SHADOW`, `TRANSFORM`
(`TRANSLATE`, `SCALE`, `ROTATE`, `SKEW`), `DEFAULT` (Tailwind `transition`: those four), `ALL`, plus `RADIUS`, `SIZE`,
`SPACING`, `INSET`, `BORDER_WIDTH`; combine with `|`. `.transition_all(t)` is `transition-all`.

How: while laying out, the wrapper reads the end state from the element's `StyleRefinement`, keeps one
parallax-motion `Motion` per property in the element's keyed state, retargets it on change (springs keep velocity)
and writes the animated value back. Frames only while something moves; reduce motion jumps (`MotionKind::Implicit`,
by the theme's `motion.reduce_motion`). Colours (shadow colours too) animate in premultiplied OKLab: even perceived
steps, no hue sweep, no grey on a fade to transparent; shadow lists lerp as Flutter's `BoxShadow.lerpList`. A
property that appears later animates from its unset value (transparent, opacity 1, 0 px, scale 1), as CSS does; the
first frame shows the end state unless `starting_style` is given, where unset parts start at the end value.

Limits:
- Needs an id (`.id(..)` first) and goes last in the builder chain (after `.bg`, `.on_click`, …).
- Styles from GPUI's `.hover(..)`, `.active(..)`, `.focus(..)` apply at paint and don't animate; drive the base
  style from state instead (`.bg(if hovered { .. })`) or use the variants module.
- `auto`, fractions, the transform origin and gradients change at once. Lengths animate in pixels (rems resolve at
  the window's rem size); `transition_delay` delays timed transitions, springs start at once.
- The transform is GPUI's own (patch 0176, [paint-transform-affine.md](paint-transform-affine.md)), set before
  `.transition`; each part animates on its own, hit testing follows it, layout doesn't move.
- Paint-only values (opacity, transform, colours) still re-render each frame: patch 0132's paint animations repaint
  a closure's own primitives, not a child subtree under a new opacity or transform.

## Variants ([variants.rs](../plugins/style/src/variants.rs))

Tailwind's variant prefixes as builder methods on any GPUI element (`VariantsExt`, blanket over GPUI's
`FluentBuilder`: `Div`, `Stateful<Div>`, `Svg`, widgets). Each is one `.when` over a value Parallax already has.
Closures run in call order on the same element, so a later variant wins, as later utilities do in Tailwind.

| Tailwind | Parallax |
|---|---|
| `data-[state=open]:bg-accent` | `.data(State::Open, &states, \|s\| s.bg(accent))` (`states`: the widget `State`s you hold) |
| `aria-selected:…` and other `aria-*` | `.when(selected, \|s\| …)` over your flag |
| `md:flex-row` / `lg:…` | `.at(SizeClass::Medium, window, \|s\| s.flex_row())` / `SizeClass::Expanded` (600 / 840 px, min-width) |
| `dark:` / `light:` | `.dark(cx, f)` / `.light(cx, f)` (the active theme's `appearance`) |
| `motion-reduce:` / `motion-safe:` | `.motion_reduce(cx, f)` / `.motion_safe(cx, f)` (theme `motion.reduce_motion` against the OS) |
| `hover:` `active:` `focus:` `focus-visible:` `focus-within:` | GPUI: `.hover` `.active` `.focus` `.focus_visible` `.in_focus` |
| `group-hover:` `group-active:` | GPUI: `.group("card")` on the parent, `.group_hover("card", f)` / `.group_active("card", f)` |

```rust
use parallax_style::variants::VariantsExt;
div().flex_col().bg(light_bg)
    .at(SizeClass::Medium, window, |s| s.flex_row())
    .dark(cx, |s| s.bg(dark_bg))
    .data(State::Open, &states, |s| s.border_color(accent))
```

Limits: `.at` reads the window's width, not a container's (use `SizeClassLayout` for a pane). Variants are decided
when the element is built, so a change shows on the next render (the theme and window notify on change). Not
supported: `group-focus:` (GPUI resolves group styles from hover and press hitboxes only) and `peer-*:` (a sibling's
state is not readable while this element is built; lift the state to the parent and use `.data` or `.when`).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
