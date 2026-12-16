# Start an app: crates, CLI, entry point

Up: [SKILL.md](../SKILL.md) · See also: [layout](layout.md), [state and widgets](state.md), [install](../../../guide/install.md), [platforms](../../../guide/platforms.md), [parallax.toml](../../../docs/cli.md)

**Depend on `parallax` only** (`parallax = "0.10"`). Never add `gpui`, `parallax-gpui*`, `parallax-widgets`,
`parallax-motion` or `parallax-platform`. GPUI is `parallax::gpui`; most daily names are in `parallax::prelude`.
`parallax-looks` (the OS looks) and the plugins (`parallax-inlay*`, `parallax-system`, `parallax-passkeys`,
`parallax-style`, `parallax-3d`) are separate dependencies on the same line. Icons are built in as `parallax::icons`.

**Use the CLI**: `cargo parallax run [android|ios|web|macos|windows|linux]`, `cargo parallax build <target>`,
`--release`. No target means this machine's desktop. Config is `parallax.toml` next to `Cargo.toml`.

**Start-up, once**: the quickest app is `fn main() -> Result<(), parallax::Error> { parallax::app("Hello",
Hello::new) }` (`parallax::android_app!("Hello", Hello::new);` on Android; on the web call it from
`#[wasm_bindgen(start)]` after `parallax::platform::web_init()`): it inits widgets, picks the neutral look, loads a
web fallback font and shows your view as the scrolling body of a `Scaffold` with an app bar
([facade-app.md](../../../docs/facade-app.md)). A view whose root is a `NavigationShell` or `Split` (anything
full-height that scrolls its own parts) starts with `parallax::app_fixed` / `android_app_fixed!` instead: a fixed
body, no outer scroll. With `parallax::run` instead: `parallax::widgets::init(cx)`, then set
a theme (none is chosen for you), and wrap the screen in `Scaffold::new("home").app_bar(..).bottom_bar(..)
.drawer(..).child(..)` for ground, insets, keyboard avoidance and a scrolling body (`.fixed()` for full-height
layouts) ([widgets-scaffold.md](../../../docs/widgets-scaffold.md)). Opening a window yourself: `cx.open_window(..)`
returns a task (from 0.7); `.detach_and_log_err(cx)` it, or await it for the handle
([migrations/0.7.md](../../../docs/migrations/0.7.md)).

**Web** needs embedded fonts (`cx.text_system().add_fonts`); `parallax::app` loads a fallback one for you.
