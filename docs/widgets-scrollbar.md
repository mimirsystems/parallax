# Scrollbar

[`scrollbar.rs`](../crates/widgets/src/scrollbar.rs) draws a scrollbar over any GPUI scroll container. It is ported
from gpui-kit's base `scrollbar.rs` (ledger: [third_party/gpui-kit/PORTED.md](../third_party/gpui-kit/PORTED.md)).
Styling contract: [widgets-styling.md](widgets-styling.md).

```rust
ScrollView::new("feed").scrollbar(Scrollbars::Auto)            // the default
VirtualList::new("mail", &state).scrollbar(Scrollbars::Mode(ScrollbarMode::Hover))
TextField::new(..).multi_line(3, Some(8), None).scrollbar(Scrollbars::Hidden)
div().relative().child(scrolled).child(Scrollbar::new("bar", &handle).axis(ScrollbarAxis::Both))
```

- **Where it is**: `ScrollView`, `VirtualList`, a multi-line `TextField` and a scrolling `Scaffold` body take
  `.scrollbar(Scrollbars)`; menus and Select/Combobox lists always show `Scrollbars::Auto`. Anything else: `Scrollbar::new(id, &handle)` as an
  absolutely positioned child of a box that holds the scrolled element at the same size. `ScrollbarHandle` covers
  `ScrollHandle`, `UniformListScrollHandle` and `ListState`.
- **Pieces**: a track along the trailing edge (the left edge in right-to-left layouts) and the bottom, with a thumb
  `content / viewport` of it long and at least `lists.scrollbar_min_thumb` (48 px). With both axes, the vertical
  track stops short of the horizontal one. No overflow, no bar.
- **Input**: drag the thumb with a mouse (followed anywhere in the window) or a finger (which claims the touch, so
  the content does not pan). Clicking the track pages one viewport less 10 % toward the click (browsers and the
  desktops do this; gpui-kit jumped the thumb there).
- **Show mode** (`ScrollbarMode`): `Always`, `Hover` (while the pointer is over the view, and while scrolling),
  `Scrolling` (fades in on a scroll, out `lists.scrollbar_idle` = 2 s later). `Scrollbars::Auto` picks by pointer
  type from one table, `ScrollbarMode::for_pointer`: a finger gets `Scrolling` (iOS and Android overlay
  indicators), a mouse or pen gets `Always` (desktop bars). A hidden bar takes no clicks.
- **Generic scroll** (`containers::scroll::ElasticScroll`, `ElasticVirtualList`): the same `.scrollbar(Scrollbars)`
  drives its overlay thumb (`ScrollModel::show_target`, one table). `Auto` is `Scrolling` there, its default: shown
  while moving, faded `ScrollMetrics::idle` (0.8 s) after. `Hover` also while the pointer is over the view, `Always`
  always, `Hidden` no thumb and no grab zone (the whole width scrolls the content).
- **Screen readers** never see it (`aria_hidden`): the scroll container's own node reports the position and takes
  the scroll actions, as UIKit's, Android's and the web's scroll indicators stay out of the tree.

## Parts, states, motion

| Parts (`ScrollbarPart`) | States | Motion (`ScrollbarMotion`) |
|---|---|---|
| `Track` (its fill shows in `Always` mode), `Thumb` | `Hovered` (the pointer on the track), `Pressed` (dragging) | `show` (`theme.motion.open`), `hide` (`theme.motion.close`), `expand` (the thumb widening from `lists.scrollbar_thumb` 6 px to `scrollbar_thumb_active` 8 px; `theme.motion.hover`) |

Reduce motion snaps all three.

## Parity

| Feature | gpui-kit | Flutter | RN / web | Parallax |
|---|---|---|---|---|
| Track, thumb, drag, min thumb | `Scrollbar` | `RawScrollbar` | `::-webkit-scrollbar` | present |
| Track click | jumps | pages (`_handleTrackTapDown`) | pages | pages |
| Auto-hide vs always | `ScrollbarMode` (app setting) | `thumbVisibility`, per platform | `showsVerticalScrollIndicator` | by pointer type (table), or a mode |
| Hover expand | yes | `isAlwaysShown` + hover (desktop) | — | present |
| RTL side | placement | `scrollbarOrientation` | browser | present (vertical bar on the left) |
| Top/left placements, entrance slide, drag throttling | yes | — | — | dropped (no need found) |

## Tests

[scrollbar/tests.rs](../crates/widgets/src/scrollbar/tests.rs): geometry rows (gpui-kit's), track paging, mode and
visibility rows, track side in LTR and RTL, thumb drags by mouse and finger, the auto-hide cycle, hidden from screen
readers, a `hide` override. Demo: the Lists screen ([examples-widgets.md](examples-widgets.md)).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
