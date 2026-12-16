# The demo: frame rate

Home's feed never ends (the posts start over a page at a time), so it is a
[`VirtualList`](widgets-lists.md) of the app's own rows (`.item`, `push_rows` per page): only the rows on screen are
built, laid out and painted, and a frame costs the same at post 20 as at post 2000. A plain `ScrollView` of every
loaded row grew every frame's layout with the feed (24 ms of app work per frame at 1180 × 820 in a release build,
77 ms at p95 past 300 posts; virtualized: 2.1 ms and 3.2 ms).

To measure: `GPUI_MEASUREMENTS=1 paraphrase --autoscroll 30` scrolls the shown place down at 2400 px/s with one
synthetic wheel event per frame (lib.rs `Autoscroll`), then logs the frames' intervals, the app's own work per frame
(from the frame's start to its paint's end, without the renderer's present) and how far Home's feed went; 2 s later
it logs `idle from here`, 5 s after that `idle 5 s done`. `GPUI_MEASUREMENTS` prints every drawn frame's
`frame duration`; between the two idle lines there should be none, or one as the scrollbar fades (an idle window
draws nothing). In the headless
Weston of `cargo parallax shot` the renderer is llvmpipe (software Vulkan), so `frame duration` and the frame
interval include software rasterizing; the app-work figure does not.

The app: [examples-demo.md](examples-demo.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
