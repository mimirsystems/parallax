# The demo: Paraphrase

[examples/demo](../examples/demo/) (package `paraphrase`) is a fake X-style social app: the showcase that uses nearly
every Parallax feature in one product-like app, on every target. Running it and its launch options:
[its README](../examples/demo/README.md). All data is generated in code and the pictures by a tool in the repo; nothing
goes over the network but Labs's web page and map.

## Modules

| File | Holds |
|---|---|
| [lib.rs](../examples/demo/src/lib.rs) | Entry points per target, the Geist fonts, the window (HDR surface where the renderer has one) in `Root` |
| [options.rs](../examples/demo/src/options.rs) | Launch options: `--appearance`, `--look`, `--size`, `--place`, `--route`, `--open`, `--autoscroll` (arguments, web query, Android extras) |
| [commands.rs](../examples/demo/src/commands.rs) | The actions, the `SHORTCUTS` table (also the `?` sheet; Escape is back), the desktop menus (`set_app_menus`) and their handlers |
| [theme.rs](../examples/demo/src/theme.rs) | The brand as data: `BRANDS` per appearance, the type `RAMP`, `Palette` (the only place colours live), `ThemeChoice` (look, mode, accent, text scale, reduce motion), `ACCENTS` |
| [data.rs](../examples/demo/src/data.rs) | The world: people, posts, threads, trends, chats, money, spaces; tables read by `Store::new` with a seeded generator |
| [art.rs](../examples/demo/src/art.rs) | `Picture`: a photo's renditions (asset files loaded at run time; [apk.rs](../examples/demo/src/art/apk.rs) reads Android's), alt text and BlurHash placeholder, picked for its drawn size and faded in; the SVG marks; looping motion (canvas) |
| [state.rs](../examples/demo/src/state.rs) | `Paraphrase`, the one app-state entity: the place, the page stacks, reactions, follows, the theme, the person's posts, messages, profile and settings (`post_new`, `reply`, `send_message`, `update_profile`, `set_text_scale`, …) |
| [nav.rs](../examples/demo/src/nav.rs) | `Place` and `PLACES`, the one `Route` enum, `push`/`back`/`open`, and the shell per window width |
| [post.rs](../examples/demo/src/post.rs) | The post row and its detail form: rich text, media grid, quote, poll, link card, action row |
| [aside.rs](../examples/demo/src/aside.rs) | The right column on wide windows: search, trends, who to follow |
| [screens/](../examples/demo/src/screens/) | One view per screen, each file's header says what it shows and how; [COVERAGE.md](../examples/demo/COVERAGE.md) lists the Parallax pieces each uses |
| [video/](../examples/demo/src/video/) | The videos on [parallax-inlay-video](inlay-media.md): one `VideoPlayer` a clip, which tile shows it, the ladder it picks a file from ([ladder.rs](../examples/demo/src/video/ladder.rs)), GPUI's overlays |

## Pictures and video

Generated art, encoded as a social app serves it, loaded when first drawn, with BlurHash placeholders; the video is an
HLS ladder on [parallax-inlay-video](inlay-media.md): [examples-demo-media.md](examples-demo-media.md).

## The OS's own views

Switches, sliders and the birthday picker are [inlays](inlay.md), made by one helper, `control` in
[screens/mod.rs](../examples/demo/src/screens/mod.rs): it sets the colour a control sits on and its label. A page that
scrolls them is wrapped in `InlayScrollGroup`. Labs's cards in
[labs/inlays.rs](../examples/demo/src/screens/labs/inlays.rs) show the other kinds, or say why one isn't there.

## The shell

The window's width picks the frame (`FRAMES` in nav.rs): under 600 px a phone (top bar, bottom tab bar, compose
button, account drawer); from 600 px X's 88 px side bar of icons beside a 600 px column;
from 1020 px the right column (290, 350 from 1100) 30 px off the centre; from 1265 px the side bar's labels (275 px).
The columns keep X's widths and sit as one group in the middle of the window. Each place keeps its own page stack (`TabStacks`), so
pushed pages slide with the platform's transition and back works per place (iOS edge swipe, Android predictive
back, Escape). Media opens over the whole window instead, side bar and tab bar included, as X's viewer does: the
window has its own page stack (`Paraphrase::window_stack`, the shell at its root) that `Route::presentation` sends
media to, with the Zoom transition; close, Escape and the platform's back pop it, and focus comes back to the shell.
No hero flies from the feed tile: heroes fly between one navigator's routes, and the tile sits in a place's navigator
nested in the shell route. Notifications and Messages carry `Badge`s with their unread counts. The account drawer (the avatar on a
phone, a swipe from the leading edge) is X's: the person and their counts, a `NavigationDrawer` of the places the tab
bar has no room for, Paraphrase Pro, and an appearance toggle. Desktop: the menus (macOS and Windows natively; on
Linux in the window's header bar where the app draws one, GNOME's client-side decorations, else a row), and keys (`n` new post, `j`/`k` the feed cursor, `g h`/`g n`/`g m`, `/` or Cmd/Ctrl+K search, `?` the
shortcuts, Cmd/Ctrl +/−/0 text size); letters never fire while typing in a field.

On iOS and Android the tab bar is the OS's ([parallax-inlay-app-bars](inlay.md)), with the same badges. On iOS its glass
floats over Home's feed and shrinks as the feed scrolls down; on other pages the content ends above it. Android's stays.
Elsewhere it is Parallax's, which hides as Home scrolls down. The engine draws the OS's bar under dialogs, sheets and
menus by itself; the shell does it for a page over the whole window (`os_tab_bar` in nav.rs).

## Frame rate

Home's feed never ends, so it is a [`VirtualList`](widgets-lists.md): a frame costs the same at post 20 as at post
2000. Measuring it with `--autoscroll`: [examples-demo-frame-rate.md](examples-demo-frame-rate.md).

## Extending it

- **A screen** reads the world from `self.app.read(cx).store` and changes it through `Paraphrase`'s methods; `new`
  observes the app entity so the screen redraws with it.
- **Moving**: `nav::push(&app, Route::Profile(3), window, cx)`; a new page is a `Route` variant with its arms in
  `view`, `parse` and `presentation` (where it shows: the place's stack or over the window, and its own transition).
- **A toast**: `state::toast("Link copied", window, cx)`: X's white toast (the theme's toast rows: an accent action label,
  a close button with a faint hover wash), above the tab bar on a phone; the same text again refreshes the one showing.
- **Data**: a lane adds its block of tables to data.rs under a `// <lane>:` comment, and one line in `Store::new`.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
