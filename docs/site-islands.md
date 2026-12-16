# Site islands

A Parallax island is a live canvas in an HTML page: `<parallax-island demo="id" data-look data-appearance>` with its
height in the HTML. [islands.js](../site/docs-gen/assets/islands.js) is the one place that mounts them (docs pages
too, [docs-site.md](docs-site.md)): it loads the demos' wasm only as an island nears the viewport, so the first screen
stays wasm-free. Each island is its own GPUI window ([web-islands.md](web-islands.md)); a page's
`<meta name="parallax-islands">` sets the load margin and the live-window cap (the homepage keeps 2, looks 3).
Posters (`.demo-idle` spans) are not interactive; docs.css lifts them on their echoes while the island is hovered.
Page controls only change attributes; islands.js remounts. Every mount gives the island's window its own theme
(`Theme::set_for_window`; neutral and dark when it names none); `data-theme` lays a page theme over the look, a
row of the host's `THEMES` ([host.rs](../guide/demos/src/host.rs)). The homepage's islands all say
`data-theme="site"`: [site_theme.rs](../guide/demos/src/site_theme.rs) maps parallax.css's greys, tube, Geist and
hard echo shadow onto the widgets' colour roles, so the widgets look like the page. The demos are guide-demos' `SITE_DEMOS`
([site.rs](../guide/demos/src/site.rs); `site_once` is the "Write it once" app in [once.rs](../guide/demos/src/once.rs),
which the page shows verbatim, `once::tests::homepage_sample_matches` checks it against site.tsx's `CODE`) and `GALLERY` ([gallery.rs](../guide/demos/src/gallery.rs)).

| Section | Island |
|---|---|
| Every platform | none: the platforms list alone |
| Write it once | `site_once`: the app the page shows ([once.rs](../guide/demos/src/once.rs), between its markers) |
| Motion | one island, a row each: `generic_slider`, `site_switch`, `site_segmented`, `site_carousel`, `site_notify` (banner and toast), `site_publish` |
| What's in the box | one island, tabs `site_widgets` (a profile screen) and `site_glass` (the owner's lens and clean pane, sized to the frame) |
| Hero, how it works, ship it | none |

The homepage shows only the generic widgets, neutral, in the site theme ([showcase.rs](../guide/demos/src/showcase.rs)).
Every homepage island says `touch="demo"`: a finger on an island drives the demo on both axes (the glass lens needs
them), and the page scrolls from outside the islands. The wheel scrolls the page over them too, unless something in
the demo scrolls that way ([web-islands-input.md](web-islands-input.md)). The Motion and viewpoints pickers pick on hover, focus, tap and click.

To add an island: a demo row in `SITE_DEMOS` (or `GALLERY`), then the element with its height in the page.
`every_demo_draws` renders every row of every table. Docs pages mount the guide's demos the same way.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
