# Spinner: the morph look (Material 3 Expressive's loading indicator)

`SpinnerLook::Morph` draws Material 3 Expressive's `LoadingIndicator`: a filled shape morphing through rounded polygons
as it turns; `Spinner::contained(true)` puts it on a round container (`ContainedLoadingIndicator`). It is a third look
of [`Spinner`](../crates/widgets/src/spinner.rs), so its screen-reader node, value, parts and reduced motion are the
spinner's ([widgets-feedback.md](widgets-feedback.md)). Ported from androidx: ledger
[third_party/androidx/PORTED.md](../third_party/androidx/PORTED.md).

```rust
Spinner::new("busy").accessibility_label("Loading").look(SpinnerLook::Morph).size(px(48.))
Spinner::new("pull").look(SpinnerLook::Morph).contained(true).value(Some(0.4)).size(px(48.))
```

## How it draws

| Piece | Code | What it does |
|---|---|---|
| Shapes | [shapes.rs](../crates/widgets/src/shapes.rs) and [shapes/](../crates/widgets/src/shapes/) | androidx graphics-shapes: `RoundedPolygon` (vertices with rounded corners → cubics grouped into corner and edge features), `Morph` (measures both outlines, maps corners to corners of the same convexity, cuts curves so both have one curve each, then interpolates) |
| Material shapes | [shapes/material.rs](../crates/widgets/src/shapes/material.rs) | the eight `MaterialShapes` the indicator uses, one enum; a `customPolygon` is a table row (points, roundings, repeats, mirroring) |
| Timing | [spinner/loading.rs](../crates/widgets/src/spinner/loading.rs) | `LoadingIndicator`'s constants and frames as pure functions |
| Painting | `fill` in [spinner.rs](../crates/widgets/src/spinner.rs) | the placed cubics as one GPUI fill path |

Endless (`indeterminate_frame`): seven shapes (soft burst, 9-sided cookie, pentagon, pill, sunny, 4-sided cookie,
oval) in a loop. Every 650 ms a spring (damping 0.6, stiffness 200) takes the morph from 0 to 1 and a quarter turn;
it ends when Compose would (about 298 ms, `estimateUnderDamped` with the 0.1 visibility threshold) and the next morph
starts from the same shape. The whole turns once every 4666 ms. Everything is a function of the time since the loop
began, so it runs as a GPUI paint animation like the other looks: no view renders and no frame is asked for (the
[idle check](motion-idle-check.md)). Its period (about 11.8 h) is where the shapes, quarter turns and turn all start
over together. Reduced motion shows its first frame, still.

With a value (`determinate_frame`): a circle (turned 18°) morphs into the soft burst as the value goes from 0 to 1,
turning half a turn counterclockwise.

Size: the shape fills 38/48 of the spinner's box (`ActiveSize` over `ContainerWidth`), scaled down further so no
shape of the sequence leaves the box as it turns (`calculateScaleFactor`). Material's size is 48 px; the theme's
`feedback.spinner.size` sizes it like the other looks, so give it `.size(px(48.))` for Material's.

Colours: the shape is the indicator part's text colour, by default `theme.colors.primary`. Contained, the container is
the `Container` part's background (default `theme.colors.secondary`) and the shape defaults to the `Container` part's
text colour, else `theme.colors.secondary_foreground`; Material's primary container and on-primary-container come from
a preset's sheet (Matter sets both on `Container`).

Each spinner builds its morph sequence once (seven morphs endless, one with a value) and keeps it in its element
state; a frame only interpolates the matched curves, places them and fills one path.

## Parity

| Feature | androidx | Parallax |
|---|---|---|
| Endless morph and turn | `LoadingIndicator()` | present |
| Progress morph | `LoadingIndicator(progress)` | present (`Spinner::value`) |
| Contained | `ContainedLoadingIndicator` | present (`contained`, any look) |
| Own polygon list | `polygons` | deferred: the shapes are internal |
| Container shape | `containerShape` | round only; the part style can change its radius |

The catalogue's `loading` page (`m3-loading`, `m3-loading-contained`) draws both against the Compose reference app's
`LoadingPage` ([looks-checks.md](looks-checks.md)).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
