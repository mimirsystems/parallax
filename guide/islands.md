# Web islands

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** keep your website a website, and drop live Parallax views into it where they earn their place. These docs
are built that way: the text is HTML, the demos are islands.

## The story

You can turn a whole site into one Parallax app. It will look right, and it will be a bad website. Search engines find
an empty page, Ctrl+F finds nothing, and everybody waits for the app to load before they can read a word.

A web page is already excellent at being a page. It just can't do what an app does. So let the page be the sea and put
small islands in it: a live slider, a moving product, a piece of glass. The visitor reads straight away, and each
island wakes up as they scroll to it and dozes off behind them.

(The same idea in a Swift or Kotlin app: [native islands](native-islands.md).)

| | A Parallax shell | HTML with islands |
|---|---|---|
| Search engines | find little text | read your headings, text and links |
| Scrolling | the app's own | the browser's: native scroll, find in page |
| Accessibility | a mirror of the canvas | real elements; each island has its own tree |
| Load | the wasm app before the first paint | HTML first; wasm loads when an island nears the viewport |

## Embed one

```html
<meta name="parallax-islands" content="margin=120px, live=8">
<script type="module" src="islands.js"></script>
<parallax-island demo="slider" data-look="matter" data-appearance="dark" style="display:block; height:160px">
  <span>A slider (loads as you scroll here)</span>
</parallax-island>
```

Each island is its own GPUI window on its own canvas; one wasm app serves them all. It sleeps out of view, drawing
nothing, and keeps its state.

| Attribute or setting | Meaning |
|---|---|
| `demo` | which view: a name your wasm host registers; changing it switches in place |
| `data-look`, `data-appearance` | the island's own theme (a look name, light or dark); changing either mounts it again |
| `pointer-input` | who has the wheel and a finger's drags over the island (below) |
| size | yours: `display: block` and a height in CSS, so nothing shifts when it mounts |
| children | a poster, shown until the island is live |
| `data-island` | `waiting`, `loading`, `live` or `failed` (no WebGPU or WebGL2), for your CSS |
| `margin`, `live` (the meta tag) | how near the viewport an island mounts (default 120px); most live windows (default 8) |

## Scrolling over an island

| `pointer-input` | What happens |
|---|---|
| `shared-with-page` | the default: a list in the view scrolls while it can, the page scrolls otherwise. Sideways drags are the view's |
| `page-only` | the wheel and every drag scroll the page; taps and clicks reach the view |
| `island-only` | the view has them all: for a drawing, a map, a lens |

Each gesture goes to one of the two and stays there; when a list reaches its end, the page gets the next gesture.

## Limits

- Past `live` windows, the island out of view longest goes back to its poster and mounts again when you return.
  Keep `live` low (WebGL2 allows about 16 contexts per page) and give every island a poster that reads alone.
- Without WebGPU or WebGL2 an island is `failed`: the page still works, so keep the poster useful.
- Each window has its own theme, so one page can show several looks side by side.

Reference: [islands guide](../docs/web-islands-guide.md), [internals](../docs/web-islands.md).
Your own views: build a wasm app that registers them and exports `mount` and `unmount` ([Platforms](platforms.md)).

Next: [Platforms](platforms.md). Up: [Which way round?](which-way-round.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
