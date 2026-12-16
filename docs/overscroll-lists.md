# Overscroll in lists, and nested scroll views

Part of [overscroll.md](overscroll.md). Patch [0212](../patches/0212-lists-overscroll.patch).

## Lists

`uniform_list` and `list` take the same values and tuning as a `div`; `.overscroll(Overscroll::None)` opts either out. The
physics is [`AxisPosition`](overscroll.md#how-it-works)'s own; only the mapping to rows is new.

| | Where it is past an edge | Rows |
|---|---|---|
| `uniform_list` | in its scroll offset, as a `div`'s | the visible range is the one at the edge, placed that much further |
| `list` | beside its offset, which stays in range (`elements/list/overscroll.rs`) | placed `past_edge` further; stretched each about its centre |

A `list` measures rows as they come near, so a row not measured yet counts as high as the measured ones are on average
(Flutter's `_extrapolateMaxScrollOffset`). The axis moves before the layout and takes what the layout measured after it
(`correctBy`), which moves nothing on screen; a row entered from below keeps its end in place. Scrolling it from code
(`scroll_to`, `scroll_by`, the scrollbar, `reset`) is `jumpTo`. A scrollbar and a screen reader read the offset in range.

## Nested scroll views

One scroll view moves with a pan, decided at its first movement (`window/scroll_pan.rs`), as measured with nested
`UIScrollView`s: the innermost that can still go that way, else the outermost that has anything to scroll, which then
goes past its edge. Reaching an edge on the way overscrolls there and hands nothing over. A view that opted out takes the
steps it can and leaves the rest to the views around it (patch 0195), as every view does with a wheel.

**Differs:** Android hands a drag over in the middle: a list that reaches its edge moves the page around it from there.
Ours stretches.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
