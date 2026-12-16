# The website

`https://xuckless.github.io/parallax/` is Parallax's homepage, published to GitHub Pages with the
[docs section](docs-site.md) by [pages.yml](../.github/workflows/pages.yml). Its look follows the owner's design
(private): the depth-is-value palette (black, carbon, graphite, steel, ash, white, tube `#FF4A1C`), Geist (OFL,
[site/fonts](../site/fonts)), square corners, 2px rules, the ruled-line ground, and three habits: flicker, parallax
depth and ghosting.

| Page | File | What it is |
|---|---|---|
| `/` | [home/index.html](../site/home/index.html), [site.tsx](../site/home/src/parallax/site.tsx), [parallax.css](../site/home/src/parallax/parallax.css) | The homepage, built by Vite and prerendered ([prerender.tsx](../site/home/src/parallax/prerender.tsx) writes its markup into `index.html`; the page hydrates it), so a fetch without script (curl, crawlers, AI agents) reads every word: the hero, platforms, how it works, code, features, start, footer |
| `/looks.html` | [web/looks.html](../site/web/looks.html), [looks.js](../site/web/looks.js), [looks.css](../site/web/looks.css) | Meet the looks: one section per look (tokens as HTML, a live island), a compare strip, the 0.6.1 widget gallery. Local preview only, never deployed or linked until the looks reach parity (owner, 2026-12-04) |

## The motion language (the owner's design)

[px/](../site/web/px) holds the owner's design ported as plain ES modules, near-verbatim (types erased, each file's
header names its source and commit): [flicker.js](../site/web/px/flicker.js) (seeded tube strikes, blinks, cuts,
idle twitches), [fx.js](../site/web/px/fx.js) (afterimage, tear slices, echo flights, the scroll and pointer driver),
[hero.js](../site/web/px/hero.js) (the 2D-canvas hero), [brand.js](../site/web/px/brand.js) and
[logos.js](../site/web/px/logos.js) (mark, wordmark and logo geometry; logos from simple-icons, CC0, Windows drawn as
four squares). [page.js](../site/web/px/page.js) is the part every page shares: `?tube=RRGGBB`, the driver, sections
striking on as they first scroll into view (shorter when scrolling fast) and idle twitches.

- **Hero.** Logos strike on at depths, hold, each silhouette arcs into its bar (820 ms, 70 ms apart) with two echoes,
  the lock pops 0.92 → 1 with two tube tear bands and a slice, then the camera swings to a three-quarter view and the
  outlined copies strike on at Z-160, Z-320 and Z-480. Pointer and scroll drive the camera. The copy stays dark until
  the lock (so the homepage's LCP is the lock, about 2.6 s in).
- **Tokens.** [docs.css](../site/docs-gen/assets/docs.css) holds the palette, Geist, `--move`/`--out` easings,
  `--echoes` (a lifted plane's tube and graphite copies) and the `px-strike`, `px-blink` and `px-reveal` keyframes;
  the docs use them quieter (a strike on the title, blinks as sections scroll in, lifts on the pager and copy).
  Only opacity and transforms animate; the ruled ground drifts as a fixed layer by transform.
- **Native scroll (deviation, owner rule).** The design ran a heavy smooth-scroll library; the site scrolls natively
  (it made phone scrolling janky). The driver reads the page's own scroll (two `// Modified` lines in fx.js), and
  section strikes still shorten with scroll speed.
- **Reduced motion.** As the design says: the hero starts locked, strikes are 200 ms fades, echoes, slices and
  twitches are off, and the hero and scroll loops sleep (they draw only when something moves).
- **Photosensitivity (deviation: WCAG 2.3.1).** Nothing large enough to pass the general flash threshold (21,824 px²)
  flashes more than three times in a second: flicker.js's `SWINGS` table caps a strike's swings by the element's
  area, and anything over its row gets a ramp (off, dim, on) instead, so the ticker and the footer wordmark only
  fade in (the wordmark is out of the idle twitches too). The design flickered at any size. The impact bands are two
  full-width bands up to 9 px tall, shown twice for 45 ms (90 ms in all) at every lock: about every 20 s while the
  hero is on screen, one flash each time.
- **Without script** every tube shows (the dark state needs the `px-js` class the page sets first).

## Islands

Live Parallax canvases in the pages: [site-islands.md](site-islands.md).

## Rules (owner)

- **Web native.** Real `<nav>`, `<button>`, headings and lists; native scrolling, text selection, find-in-page and
  zoom. CSS or SVG over JS, JS over wasm; wasm only where a live Parallax widget is the point.
- **Phones.** Nothing may widen the layout viewport (`main` clips sideways overflow, grids use `minmax(0, 1fr)`).
- **AI agents.** The line "AI agents: read SKILL.md first" stays in the page as text, with the
  `ai-agent-instructions` meta tag and `rel="alternate"` links to `skill.md`, `llms.txt` and `llms-full.txt`.
- **Claims follow docs/.** Feature copy names only what the docs say ships. No OS names next to a look's name.
- **Trademarks.** The footer's fine print names the marks' owners.

## Running it

```sh
scripts/apply-patches.sh                                   # once per checkout
cargo run -p docs-gen -- --guide guide --skill skills/parallax/SKILL.md --out target/site/parallax \
  --site-url https://xuckless.github.io/parallax/          # the homepage and docs (add the demos: docs-site.sh)
cd target/site && python3 -m http.server 8080              # open http://127.0.0.1:8080/parallax/
scripts/gallery-preview.sh                                 # everything with live islands and the looks page, on
                                                           # http://127.0.0.1:8090/parallax/looks.html
```

docs-gen's `ASSETS` table ships the homepage's files; add a row for a new one. The looks page is not in it: only
[docs-site.sh](../scripts/docs-site.sh) `--gallery` copies it (with `looks.json` from guide-demos' `look_tokens`
example and the demos built with the `gallery` feature, which adds the 3D viewport); gallery-preview.sh runs that.

## Deploying

pages.yml runs on pushes to `main` that touch the site or what it builds on, and by hand. The `github-pages`
environment deploys from the default branch only. It runs [docs-site.sh](../scripts/docs-site.sh) `--release`, which
builds the demos' wasm with LTO, one codegen unit and `opt-level = "s"` (`CARGO_PROFILE_RELEASE_*`, this build
alone), then `wasm-opt -O`.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
