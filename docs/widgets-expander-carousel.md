# Expander row and carousel

Two GNOME (libadwaita) widgets with no other Parallax equivalent, behaviour only: every look styles them through the
theme ([widgets-styling.md](widgets-styling.md)). Facts come from libadwaita's public docs
([ledger](../third_party/libadwaita/PORTED.md)); docs only, no LGPL source read.

## Expander

[expander.rs](../crates/widgets/src/expander.rs): AdwExpanderRow. A header [`Button`](widgets-button.md) with a title,
a subtitle and an arrow that turns from down to up, the row's children revealed below it by the shared slide-down
reveal ([reveal.rs](../crates/widgets/src/reveal.rs): the content's measured height, clipped from nothing). An optional
[`Switch`](widgets-toggles.md) (`enable_switch`) turns the expansion off.

```rust
Expander::new("wifi").title("Wi-Fi").subtitle("Connected").state(state).enable_switch(true)
    .on_change(|next, _, cx| /* store next */).child(network_rows)
```

The state is one value, `Disclosure { Off, Collapsed, Expanded }`, and one table, `Disclosure::next`:

| State | Header (click, tap, Enter, Space) | Switch on | Switch off |
|---|---|---|---|
| `Collapsed` | `Expanded` | no change | `Off` |
| `Expanded` | `Collapsed` | no change | `Off` |
| `Off` | rejected | `Expanded` | no change |

Turning the switch on expands and off collapses (the docs are silent; GNOME Settings behaves so). Controlled: the app
stores what `on_change` reports and renders it back. Screen readers: the header is a button named by the title with
`expanded`, disabled while the row is off; the switch is "Enable <title>"; collapsed content leaves the tree.

| Parts | States it sets | Motion |
|---|---|---|
| `Header` (forwarded to the button's `Surface`), `Title`, `Subtitle`, `Arrow` (its text colour paints the arrow), `Content` | `Open` (expanded), `Disabled` (off) | `ExpanderMotion { reveal, arrow }` (`theme.motion.open`, `toggle`) |

## Carousel

[carousel.rs](../crates/widgets/src/carousel.rs): AdwCarousel and AdwCarouselIndicatorDots. The app keeps a
`CarouselState` (page, position, drag), listens for `CarouselEvent::PageChanged`, and draws the pages as children of
`Carousel::new(id, &state)`; `CarouselDots::new(&state)` reads the same state. It fills a parent of definite height;
under one without, it is as tall as its pages (at rest, the shown page; while moving, the tallest).

```rust
let photos = cx.new(CarouselState::new);
Carousel::new("photos", &photos).accessibility_label("Photos").spacing(px(12.)).children(pages)
CarouselDots::new(&photos)
```

A mouse drag (past a 2 px slop, so a click stays a click; followed window-wide, so it may leave the carousel) or a finger's horizontal drag (competed for in the
touch arena, so taps and vertical pans pass) moves the pages with the pointer, one page either way at most. On release,
parallax-motion's least-squares tracker gives the velocity and Flutter's `PageScrollPhysics` picks the page (faster
than `toleranceFor`'s velocity: half a page its way, then round); the pages spring there on `motion.snap`. Keys (the
carousel is a tab stop): Left and Right a page (mirrored in right to left), Home and End the ends;
`CarouselState::scroll_to` from code (before the first render the page is kept, then clamped to the pages there are,
which reports `PageChanged`). The dots grow and brighten with how near the position is to their page.

Screen readers: a group named by `accessibility_label`; each page a group "Page N of M". At rest a page out of view
is not built (Flutter's PageView, `cacheExtent` 0): no content nodes and no tab stops, so focus never lands off screen; the dots are decorative. Deferred: the scroll wheel, vertical carousels, long swipes.

| Parts | States it sets | Motion |
|---|---|---|
| `Viewport`, `Page`, `Dots`, `Dot` (one sheet, `theme.styles.carousel`, for both widgets) | `Pressed` (dragged), `FocusVisible` (viewport); `Selected` (the page's dot) | `CarouselMotion { snap }` (`theme.motion.swipe`) |

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
