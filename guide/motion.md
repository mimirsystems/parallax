# Motion

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** you say where a thing should be, and Parallax moves it there like a real object would. You never write
frames, and nothing runs while nothing moves.

## The story

Push a drawer and it doesn't teleport. It starts, speeds up, settles. Push it back halfway and it turns around from
where it is, with the speed it has. Our eyes have watched real things do this all our lives, so an app that jumps, or
that finishes an old animation before listening to you, feels broken even when nobody can say why.

Most animation code describes a film: start here, end there, 300 milliseconds. Interrupt the film and it jumps. So
Parallax describes a *place* instead. "The panel belongs at 300 px." Change your mind mid-way and the same spring
carries on to the new place. That one idea covers a button press, a list making room for a new row, a finger letting
go of a card, and a whole page sliding in.

For the people using your app: they can always interrupt, nothing feels stuck, and if they asked their phone for less
motion, they get it without you writing a line.

| You want | Use |
|---|---|
| one number, size or colour to follow your state | `window.animated` (next) |
| an element's whole style to ease when it changes | `.transition(..)` from `parallax-style` ([below](#styles-that-ease)) |
| neighbours to move aside | `.animated_layout` |
| a little scene, step by step | a chain, `.animate(id)` |
| one page to become the next | a `Navigator` |
| a finger to hold it | `Motion<T>` with `track` and `release` |

## A value that follows its target

`window.animated(key, target, transition, cx)` returns the current value; change the target and it animates there,
keeping its velocity.

```rust demo=animated
fn demo_animated(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*, widgets::*};
    let wide = window.use_keyed_state("wide", cx, |_, _| false);
    let width = window.animated("width", px(if *wide.read(cx) { 300. } else { 80. }), Spring::GENTLE, cx);
    div().flex().flex_col().gap_2()
        .child(div().h(px(24.)).w(width).bg(rgb(0xff4a1c)))
        .child(Button::new("toggle").child("Toggle").on_click(move |_, _, cx| {
            wide.update(cx, |wide, cx| { *wide = !*wide; cx.notify(); })
        }))
}
```

A transition is `Spring::GENTLE` (also `WIGGLY`, `SNAPPY`) or `Timing::new(duration, Curves::EASE_IN_OUT)`. Every
Flutter curve is a constant on `Curves`. `Motion<T>` is the same thing as a field, with `track` and `release` for
gestures.

## Styles that ease

If you know CSS, this is `transition`. Write how the element looks now; when that changes, it eases. From the
`parallax-style` crate (`parallax-style = "0.10"`):

```rust
use parallax_style::transition::{Props, TransitionExt};

div().id("card").bg(if on { accent } else { surface }).scale(if pressed { 0.95 } else { 1. })
    .transition(Props::COLORS | Props::TRANSFORM, Spring::SNAPPY)   // last in the chain
```

The crate also has Tailwind's variants and named animations, shared elements that morph, stagger and scroll-driven
motion: [styles](../docs/plugin-style.md), [morphs and stagger](../docs/plugin-style-motion.md).

## Siblings that move

`.animated_layout(scope, transition)` on a parent: each child added after it moves to its new place by the transition
when a sibling is added, removed, resized or moved. Key children that come and go with `keyed_child(key, child)` or
`keyed_children(pairs)`; plain `child` keys them by position. Reduce motion makes it a jump.

```rust demo=animated_layout
fn demo_animated_layout(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*, widgets::*};
    let cards = window.use_keyed_state("cards", cx, |_, _| vec![1_usize, 2, 3]);
    let (add, flip) = (cards.clone(), cards.clone());
    let shown = cards.read(cx).clone();
    div().flex().flex_col().gap_2().w(px(260.))
        .child(div().flex().gap_2()
            .child(Button::new("add").child("Add").on_click(move |_, _, cx| {
                add.update(cx, |cards, cx| { let next = cards.iter().max().map_or(1, |n| n + 1); cards.insert(0, next); cx.notify(); })
            }))
            .child(Button::new("flip").child("Reverse").on_click(move |_, _, cx| {
                flip.update(cx, |cards, cx| { cards.reverse(); cx.notify(); })
            })))
        .child(div().flex().flex_col().gap_2()
            .animated_layout("cards", Spring::GENTLE)
            .keyed_children(shown.into_iter().map(|n| {
                let cards = cards.clone();
                let card = div().id(n).h(px(36.)).px_3().flex().items_center().rounded_md()
                    .bg(rgb(0xff4a1c)).text_color(rgb(0xffffff)).child(format!("Card {n}: tap to remove"))
                    .on_click(move |_, _, cx| cards.update(cx, |cards, cx| { cards.retain(|c| *c != n); cx.notify(); }));
                (n, card)
            })))
}
```

## Chains

`.animate(id)` on an element, then effects as data: `fade_in`, `slide_x`, `move_y`, `scale`, `tint`, `shake`.
`.then()` starts the next row after the last.

```rust demo=chain
fn demo_chain(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{motion::*, prelude::*};
    use std::time::Duration;
    div().size(px(48.)).bg(rgb(0xff4a1c))
        .animate("chip")
        .fade_in().duration(Duration::from_millis(300))
        .then().scale(0.6, 1.)
}
```

Presets for entering and exiting (`FadeIn`, `SlideInUp`, `ZoomIn`, `BounceIn`, …) work with `Presence`, which keeps a
removed child while it leaves. `AnimateList` staggers children.

## Pages

A `Navigator` is a page stack with per-platform transitions and back handling.

```rust
let nav = cx.new(|cx| Navigator::new([Route::new(|_, _, _| home().into_any_element()).name("/")], cx));
nav.update(cx, |nav, cx| drop(nav.push::<()>(Route::new(|_, _, _| detail().into_any_element()), window, cx)));
```

The transition per target (Android predictive back, iOS Cupertino, Windows and Linux zoom) comes from the behaviour
table; `Route::page_transition` overrides it. Heroes fly shared elements between routes.

Glass can *arrive* by its optics instead of fading in: `Arrive` ([arrive](../docs/motion-arrive.md)).

Reference: [motion](../docs/motion.md), [values](../docs/motion-values.md), [navigator](../docs/motion-navigator.md),
[page transitions](../docs/motion-page-transitions.md).
API: [docs.rs/parallax-motion](https://docs.rs/parallax-motion), [api/parallax-motion.txt](../api/parallax-motion.txt).

Next: [Glass](glass.md). Up: [Guide](README.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
