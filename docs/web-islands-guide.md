# Web islands: a guide for site authors

How to build a website with Parallax: the page is plain HTML and CSS, and Parallax appears as islands, live GPUI
views dropped in where something needs interaction or rendering. How the islands work inside (patches, sleep and
focus tables, checks): [web-islands.md](web-islands.md).

## Why islands, not a Parallax shell

A website whose pages are one GPUI canvas, with HTML only as native views inside it, loses what the web is good at.
Islands keep it:

| | Parallax shell with HTML views | HTML shell with islands |
|---|---|---|
| Search engines | read the canvas's semantics tree at best | read your HTML: headings, text, links |
| Scrolling | the app's own scroll, off the browser's | the browser's native scroll, overscroll and find-in-page |
| Accessibility | the semantics DOM mirrors the canvas | real elements everywhere; each island has its own semantics tree |
| Load | the wasm app before the first paint | HTML and CSS first; wasm loads only when an island nears the viewport |
| Cost | one window, every pixel drawn by GPUI | one small window per island; out of view it draws nothing |

Use an island where GPUI earns it: a widget, a motion, glass, a canvas that is hard in CSS. Keep prose, navigation,
forms and layout in HTML. A Parallax *app* on the web (an app, not a site) is still one window:
[getting-started-web.md](getting-started-web.md).

## Embedding

```html
<meta name="parallax-islands" content="margin=120px, live=8">
<script type="module" src="islands.js"></script>
<parallax-island demo="slider" data-look="matter" data-appearance="dark" style="display:block; height:160px">
  <span>Slider (loads when you scroll here)</span>
</parallax-island>
```

[islands.js](../site/docs-gen/assets/islands.js) defines the element; the demo bundle (`pkg/guide_demos.js`) sits
beside it. The element is a stable API, changed only additively.

| Attribute or setting | Meaning |
|---|---|
| `demo` | Which view to show: a row of the host's demo table ([host.rs](../guide/demos/src/host.rs) `DEMOS`); changing it switches in place |
| `data-look`, `data-appearance` | The island's own theme (a look name, `light` or `dark`); changing either mounts it again |
| `pointer-input` | Who has the wheel and a finger's drags over the island; next section. Changing it applies from the next gesture |
| `touch="demo"` | The old spelling of `pointer-input="island-only"`, for fingers only: the view keeps every touch |
| size | Yours: set `display: block` and a height in CSS so nothing shifts when it mounts |
| children | A poster, shown until the island is live |
| `data-island` | `waiting`, `loading`, `live`, `failed` (no WebGPU or WebGL2): style each state |
| `island-live`, `island-failed` | Bubbling events; `failed` carries the error |
| `<meta name="parallax-islands">` | `margin`: how near the viewport an island mounts (default `120px`, so the first screen loads no wasm); `live`: most windows at once (default 8) |

## Scrolling over an island

| `pointer-input` | Wheel and trackpad | A finger's drag |
|---|---|---|
| `shared-with-page` (default) | The view's while something in it scrolls that way, the page's otherwise | Up or down: the same, and a vertical slider keeps its own. Sideways: the view's |
| `page-only` | The page's | The page's |
| `island-only` | The view's, always | The view's, always |

Each gesture goes to one of the two, and stays there: a list that reaches its end mid-swipe keeps the swipe, and the
page gets the next one. Taps, clicks, hover and mouse drags always reach the view. Use `page-only` for a view to look
at and tap, `island-only` for one that needs every drag (a drawing, a map, a lens), and leave the page room to scroll
beside that one. What each browser allows: [web-islands-input.md](web-islands-input.md).

## Limits to design around

- **Live windows.** A page holds at most `live` windows. Past it, the island out of view longest goes back to its
  poster and mounts again when you scroll to it, so give every island a poster that reads on its own. On WebGL2
  each window holds a context and Chromium allows 16 per page; keep `live` low (the homepage uses 2).
- **State.** An island out of view sleeps and keeps its state; an evicted one starts again.
- **No graphics.** Without WebGPU or WebGL2 an island is `failed`: keep the poster useful, the page still works.
- **One look per island.** Each window has its own theme (`Theme::set_for_window`), so one page can show several
  looks side by side.
- **Reserve space.** The page, not the island, owns its size. Resizing the element resizes the window.

## Your own views

The demo ids are guide-demos'. Your own site builds its own wasm app the same way: a host that registers a table of
views and exports `mount(id, element)` / `unmount(element)`, opening one window per element with `parallax::web::window_canvas`
([web-islands.md](web-islands.md#in-rust)). Point `islands.js` at your bundle by serving it as `pkg/<your>.js`
next to the script after changing its `BUNDLE` constant.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
