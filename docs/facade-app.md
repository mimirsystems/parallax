# The ten-line app: `parallax::app`

[app.rs](../crates/parallax/src/app.rs) in the [facade](facade.md). One call opens a window that looks right on every
target; `parallax::run` stays for apps that set things up themselves. Example: [hello-app](../examples/hello-app/src/lib.rs).

```rust
// main.rs: desktop and iOS
fn main() -> Result<(), parallax::Error> {
    parallax::app("Hello", hello_app::Hello::new)
}
// lib.rs: Android and the web
parallax::android_app!("Hello", Hello::new);
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    parallax::app("Hello", Hello::new).ok();
}
```

`Hello::new` is the usual `fn(&mut Window, &mut Context<Hello>) -> Hello`; its `render` returns the page's content.

## What it does

1. Applies the platform behaviour row, as [`run`](platform-feel.md) does (gesture feel, page transitions, back keys).
2. `widgets::init`; on the web, when the app loaded no font, the facade's fallback UI font (Geist Regular, 126 KB,
   SIL OFL 1.1, [fonts/](../crates/parallax/fonts/OFL.txt)): a browser gives GPUI none.
3. Opens one window titled `title` (on Android one per Activity), with the chrome of its target's row (below).
4. Picks the look: `Theme::neutral` on every target, following the OS's light or dark setting
   (`Theme::sync_system_appearance`) while the window lives. A different look: use `run` and set it.
5. Mounts `Root` around a [`Scaffold`](widgets-scaffold.md) with an `AppBar` titled `title` and the view as its
   scrolling body (`app_fixed`: its fixed body, below).

## Window chrome per target

`APP_CHROME` in app.rs, one row per target:

| Target | Chrome | Why |
|---|---|---|
| Linux | `WindowChrome::Client` | GNOME's Wayland gives no server decorations; the Scaffold draws the bar (drag, double click, controls) |
| macOS, Windows | `WindowChrome::Native` | the OS's own title bar |
| iOS, Android, web | `Native` (no title bar) | |

## Per target

| Target | Entry | Notes |
|---|---|---|
| macOS, Windows, Linux, iOS | `fn main` calls `parallax::app` | as `run` |
| Web | `#[wasm_bindgen(start)]` calls `web_init`, then `parallax::app` | the app needs `wasm-bindgen` |
| Android | `parallax::android_app!(title, build)` | `title` a literal or `const`, `build` a function path (they go into a plain function pointer) |

## Fixed body

`parallax::app_fixed(title, build)` (Android: `parallax::android_app_fixed!(title, build)`) mounts the view as a
fixed body (`AppBody::Fixed`, `Scaffold::fixed`): it fills the window under the app bar and never scrolls as a whole.
Use it when the view's root is a `NavigationShell`, a `Split` or any full-height layout that scrolls its own parts;
under `app` such a root would sit in a scroll view. The choice is the app's, by name: `app` cannot see what a view
renders (a `Render` impl returns an opaque element), so there is no detection.

For slots (a drawer, a tab bar) return your own `Scaffold` from a view opened with `run` and `Root`: `app`'s view is
the body, so a second Scaffold inside it would scroll inside the first.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
