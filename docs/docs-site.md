# The docs site

https://parallaxrs.dev/docs/ is the [user guide](../guide/README.md) as static HTML: real text that
people can select and that crawlers and LLMs read, code highlighted at build time, and a live demo after each
`rust demo=<id>` block. Build: [docs-site.sh](../scripts/docs-site.sh); published by
[pages.yml](../.github/workflows/pages.yml) beside the homepage; checked by CI's `docs site` job ([ci.md](ci.md)).

The domain is GitHub Pages' custom domain for this repo (DNS on the owner's Cloudflare, set in the repo's Pages
settings, not a CNAME file), so the old `https://xuckless.github.io/parallax/<path>` links answer with a 301 to
`https://parallaxrs.dev/<path>`. The site lives at the root: the guide's base is `/`.

## Run it locally

```sh
scripts/apply-patches.sh
scripts/docs-site.sh target/site/parallax          # add --release for the size Pages ships
cd target/site && python3 -m http.server 8080      # open http://127.0.0.1:8080/parallax/docs/
```

It needs `cargo-parallax` and `wasm-bindgen-cli` on PATH ([cli-web.md](cli-web.md)).

## docs-gen

[site/docs-gen](../site/docs-gen/src/main.rs) (a dev tool, pulldown-cmark and syntect, both MIT) writes:

| Output | From |
|---|---|
| `docs/<page>.html` and `docs/<page>.md` | each guide page, in [llms.txt](../guide/llms.txt)'s order and sections ([nav.rs](../site/docs-gen/src/nav.rs)); a guide page missing from llms.txt fails the build |
| `docs/index.html` | a redirect to the first page (`README.html`) |
| `llms.txt`, `llms-full.txt` | llms.txt as is; every page concatenated |
| `skill.md`, `skill/` | [SKILL.md](../skills/parallax/SKILL.md) and the notes it links to, every link made a full URL ([skill.rs](../site/docs-gen/src/skill.rs)): skill and guide pages on the site, the rest on GitHub |
| `docs/docs.css`, `docs.js`, `islands.js`, `fonts/` | [assets/](../site/docs-gen/assets/), Geist from [site/fonts](../site/fonts/OFL.txt) |
| `index.html`, `home.css`, `home.js`, `px/`, icons | the homepage from [site/web](../site/web) ([site.md](site.md)) |

[markdown.rs](../site/docs-gen/src/markdown.rs) gives headings ids, turns `page.md` links into `page.html` and repo
links (`../docs/x.md`) into GitHub links, gives h2 and h3 a link to themselves, inlines local SVG images (the brand page's mark and wordmark), and
highlights code into `hl-*` classes that docs.css colours. [page.rs](../site/docs-gen/src/page.rs) is the shell:
title, description (the first paragraph outside a quote), canonical URL, `rel=alternate` links to SKILL.md, the
page's Markdown and llms files, the `ai-agent-instructions` meta tag, the nav (guide sections, then "For AI agents"
and "API on docs.rs" rows from its `AGENT_FILES` and `CRATES` tables), prev/next and the footer with the platform
marks' fine print. A page's footer (the rule and two "Last updated" lines [docs-stamp.sh](../scripts/docs-stamp.sh) writes) renders as a small muted `.stamp` block
under the article ([markdown.rs](../site/docs-gen/src/markdown.rs) `STAMP`). Every page must carry the guide's `> **AI agents: read SKILL.md first**` line; docs.css draws it
as a quiet line under the title. On phones the nav hides behind Menu (an SVG icon): one `closed`/`open` state in
docs.js, toggled by the button and closed by a tap outside, Escape or a picked link, with `aria-expanded` in step.

## Live demos

[guide-demos](../guide/demos/src/lib.rs) holds each `demo_<id>`; [host.rs](../guide/demos/src/host.rs) adds the
`DEMOS` table (id → fn; `every_demo_has_a_row` fails until a new demo has its row) and the web bundle's
`mount(id, element)` and `unmount(element)`. Each demo is a `<parallax-island>` ([web-islands.md](web-islands.md)):
its own GPUI window in one wasm app, mounted as it nears the viewport by [islands.js](../site/docs-gen/assets/islands.js),
which [docs.js](../site/docs-gen/assets/docs.js) imports. Every demo in view is live; those out of view sleep. Each
demo's height is reserved in the HTML (`DEMO_HEIGHTS` in markdown.rs, 160 px otherwise), so mounting never shifts
the page. Every demo but the looks page's (`DEMOS_IN_OS_LOOKS`) carries `data-theme="site"`, so its widgets draw in the docs' own palette, type and square corners
(the homepage's theme, [site_theme.rs](../guide/demos/src/site_theme.rs): the docs CSS uses the same tokens). Semantics are on, so each demo is in the accessibility tree where it stands. A wheel or a vertical
swipe over a demo scrolls the page, unless something in the demo scrolls that way
([web-islands-input.md](web-islands-input.md)); taps and sideways drags reach the demo, and demos that scroll inside
(`DEMOS_THAT_SCROLL` in markdown.rs) get `touch="demo"` and keep the finger. Without WebGPU or WebGL2
a demo says so in its box. CI's `docs site` job builds the site and runs [islands-check.sh](../scripts/islands-check.sh).

The shell speaks the site's motion language ([site.md](site.md)), quieter: the title strikes once, sections and code
blocks blink on as they scroll in (scroll-driven animations, where the browser has them), the nav's current page
blinks its tube bar, h2 and h3 carry a sheared-bar link to themselves, the pager and copy button lift on their echoes
and the copy button restrikes when it copies. With `prefers-reduced-motion`, strikes are 200 ms fades and nothing
blinks or lifts.

Headless Chromium whose WebGPU draws nothing falls back to WebGL2 and logs gpui_renderer_wgpu's "device lost" for the
dropped probe device; with a working WebGPU or none at all, a page logs no errors.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
