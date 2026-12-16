# System UI

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** ask the operating system to do its own things (show an alert, pick a photo, share a link) with one Rust
call each. The same call works on all six platforms, and you get the answer back.

## The story

Some windows don't belong to your app. When you share a photo, the sheet that slides up knows the person's friends,
their printers, their notes. Your app never sees any of that, and shouldn't. The same goes for the file picker, which
can reach files your app has no right to look at until they choose one.

Only the system can draw these, and every system has its own way of asking. Learning six of them to say "delete this?"
is silly. So there is one function per question. You ask, you wait, you get the answer. Where a system has no such
thing, a Parallax widget asks instead, so your code never has to check.

People get the sheet they already know and their privacy settings apply. (For an OS view *on your page*, such as a
map or a switch, you want an [inlay](inlays.md): [Which way round?](which-way-round.md))

## Ask something

```toml
parallax = "0.10"
parallax-system = "0.10"
```

```rust
parallax::widgets::init(cx);            // and a theme: Theme::neutral(..).set(cx) (theming.md)
parallax_system::init(cx);              // after the widgets: the fallbacks draw with them
let answer = alert(window, cx, Alert::new("Delete the file?").message("This cannot be undone.")
    .button(AlertButton::cancel("Cancel")).button(AlertButton::destructive("Delete")));
cx.spawn(async move |_| if let Ok(Some(1)) = answer.await { /* delete */ }).detach();
```

Each call returns a GPUI `Task<Result<_, Error>>` that answers once.

| Call | Answers |
|---|---|
| `alert`, `action_sheet` | `Option<usize>`: the button |
| `popup_menu`, `el.native_context_menu(…)` | `Option<MenuItemId>` |
| `set_app_menus` + `AppMenuBar::new()` | the app menu bar |
| `pick_date` | `Option<DateTime>` |
| `share` | `ShareOutcome` |
| `pick_files`, `pick_images`, `save_file` | picked files, a saved file |
| `pick_colour` | `Option<Hsla>` |
| `route(Item)` | `Native`, `Fallback` or `Unsupported` on this target |

`Error` is `Busy`, `Unavailable`, `NeedsUserActivation` (web), `NoWindow`, `Invalid` or `Os`. Option structs are
`#[non_exhaustive]`: build them with `new` and the builders.

Until 0.8 this crate was called `parallax-native-ui` ([migrating](../docs/migrations/0.9.md)).

API: [docs.rs/parallax-system](https://docs.rs/parallax-system), [api/parallax-system.txt](../api/parallax-system.txt).

Reference: [docs/system.md](../docs/system.md), [plugins](../docs/plugins.md).
Write your own: `cargo parallax new --plugin <name>`.

Next: [Passkeys](passkeys.md). Up: [Which way round?](which-way-round.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
