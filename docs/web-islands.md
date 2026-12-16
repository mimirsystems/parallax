# Web islands: many GPUI windows on one page

An HTML page with live GPUI views in it: each island is its own GPUI window on its own `<canvas>`, one wasm app
serves them all, islands in view are live and islands out of view sleep. Upstream gpui_platform_web allows one window per
page; the fork's patches [0164](../patches/0164-web-multiple-windows.patch) (many windows),
[0165](../patches/0165-web-window-sight.patch) (sleep out of view), [0166](../patches/0166-web-window-focus.patch)
(focus) and [0167](../patches/0167-web-native-view-window-ids.patch) (native-view ids) lift it.

## For a page: `<parallax-island>`

[islands.js](../site/docs-gen/assets/islands.js), served at `/parallax/docs/islands.js`, defines the element. Stable
API, change it only additively:

```html
<meta name="parallax-islands" content="margin=120px, live=8">
<script type="module" src="/parallax/docs/islands.js"></script>
<parallax-island demo="slider" style="display:block; height:160px">poster</parallax-island>
```

| Part | Meaning |
|---|---|
| `demo` | A guide-demos id ([host.rs](../guide/demos/src/host.rs) `DEMOS`); changing it switches the demo in place |
| `data-look`, `data-appearance` | Read by the demo host off the element; changing either mounts the island again |
| `pointer-input` | Who has the wheel and a finger's drags: `page-only`, `shared-with-page` (default) or `island-only` ([web-islands-input.md](web-islands-input.md)). `touch="demo"` is the old spelling of `island-only`, for fingers only |
| size | The page's: reserve the height and `display: block` in its own CSS, so nothing shifts when it mounts |
| children | A poster (wrapped once in a `<span>`), hidden while the island is live and back when it waits or fails |
| `data-island` | `waiting`, `loading`, `live` or `failed` (no WebGPU or WebGL2, or the demo would not start), for CSS |
| events | `island-live`, `island-failed` (detail: the error), bubbling |
| `<meta name="parallax-islands">` | `margin`: how near the viewport an island mounts (default `120px`, so the first screen loads no wasm); `live`: most windows at once (default 8), counting ones still opening. An invalid value falls back to its default with a console warning |

The bundle (`pkg/guide_demos.js` beside islands.js) loads when the first island comes within `margin`. Past `live`
windows, the showing island (live or still opening) out of view longest closes to its poster (`waiting`), mounting
again when near (WebGL2: one context per window, 16 per page); `STEPS` is its life, and each mount's token stops a superseded one settling.

## In Rust

- `cx.open_window` works any number of times on the web. Each window's canvas is appended to `<body>`, tagged
  `data-gpui-window="<id>"`; `parallax::web::window_canvas(handle)` returns it, the app moves it where the window
  belongs (it fills its parent), and `gpui_web::window_id_of(canvas)` reads the id back. guide-demos' `mount(id,
  element)` does that (a promise; the window opens with `focus: false`), `unmount(element)` closes it.
- Graphics are one state, `Graphics { Pending, Ready, Unavailable }`. Windows share the WebGPU device; on WebGL2
  each later window gets its own context ([upstream-notes-2.md](upstream-notes-2.md)), lost on purpose when it
  closes. Without graphics, the app still launches: a window opened at launch fails and gpui_platform_web shows its notice
  in its place; later windows (islands) fail quietly, and islands.js marks them `failed`.
- Each window has its own input listeners, IME mirror, resize observer and semantics tree; parallax-web's `DomIds`
  name the window in element ids (`px-<window>-semantic-node-<node>`, `px-<window>-text-editing-element`), native
  views are `gpui-native-view-<window>-<n>`, and both layers follow the canvas where the app puts it.

## Sleep and focus

Pure tables, the spec: `window_sight.rs` (0165) and `window_focus.rs` (0166).

| Sight × event | Next | Action |
|---|---|---|
| in view × frame wanted / resize | in view | animation frame / draw at once |
| in view × left (64 px margin) | out of view, nothing owed | none |
| out of view × frame wanted or resize | out of view, owed | none |
| out of view, owed × entered | in view | animation frame |
| out of view, nothing owed × entered | in view | none (the last frame stays) |

GPUI hears `visible` while the page shows and the canvas is in view, `active` while also the page is active and the
window holds the focus. The focus is the last window clicked, whose IME mirror took focus, or that GPUI activated;
a window opened with `focus` takes it only when no window holds it. A click comes from the browser, outside GPUI, so
the windows hear it at once and the clicked window is active for that same pointerdown (a touch's first tap); other
focus changes happen inside GPUI updates, so windows hear them in a task of their own. Page states are [web-lifecycle.md](web-lifecycle.md)'s.

## Checks

- `scripts/patch-test.sh window_sight window_focus`: `frame_loop` (12 rows), `window_status`, `window_reports`,
  `focus` (10 rows), `view_with_focus`; in CI's patch-tests.
- [islands-check.sh](../scripts/islands-check.sh) `<site dir>` (CI's `docs site` job, headless Chromium) runs
  [islands-check.mjs](../scripts/islands-check.mjs): overlays page, every island live in its own window, drawn at
  once, a semantics tree each with unique ids, `touch-action` per island, `pointer-input` changed live, a demo
  switched to an invalid one and back stays live in one window (a superseded mount settles nothing); sliders page,
  the spinner draws in view and with every island out of view nothing draws and no animation frame runs; a written
  page of 24 islands, scrolled down and back: at most 8 windows, evicted islands wait and remount, no context lost.

Measured 2026-12-04, headless Chromium 158 (WebGL2), release build without wasm-opt: spinner 60 fps, progress 30 fps
beside it, static demos 0 fps idle; every island out of view: 0 rAF callbacks in 5 s, main thread 0.06 % busy (before:
the one live spinner kept 60 rAF/s, 3.4 %). wasm +29.9 KB (+0.13 %), gzip +6.7 KB.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
