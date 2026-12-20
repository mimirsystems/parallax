# Native OS UI: `parallax-system`

The first plugin in this repository ([plugins/system](../plugins/system/src/lib.rs)): one
function per piece of OS UI, the same on every OS. It keeps the plugin contract ([plugins.md](plugins.md)): it
depends on `parallax` only and the facade does not re-export it, so apps add both.

```toml
parallax = "0.4"
parallax-system = "0.4"
```

```rust
parallax::widgets::init(cx);            // and a theme: Theme::neutral(..).set(cx) (widgets-theme.md)
parallax_system::init(cx);            // after the widgets: the fallbacks draw with them
let answer = alert(window, cx, Alert::new("Delete the file?").message("This cannot be undone.")
    .button(AlertButton::cancel("Cancel")).button(AlertButton::destructive("Delete")));
cx.spawn(async move |_| if let Ok(Some(1)) = answer.await { /* delete */ }).detach();
```

## The API (Tier A of the plugin)

| Call | Answers | Cancelled |
|---|---|---|
| `alert(window, cx, Alert)` | `Option<usize>`: the button | Escape and back choose the `Cancel` button |
| `action_sheet(window, cx, ActionSheet)` | `Option<usize>` | the `Cancel` action, else `None` |
| `popup_menu(window, cx, point, Vec<NativeMenuItem>)` | `Option<MenuItemId>` | `None` |
| `el.native_context_menu(id, items, on_select)` (`Styled`: the calls size its wrapper, `.flex_1()`) | `on_select(&MenuItemId)` | nothing |
| `set_app_menus(cx, Vec<Menu>)` + `AppMenuBar::new()` | menu actions dispatch as GPUI's | — |
| `pick_date(window, cx, DatePick)` (Date, Time, DateTime; min, max, minute interval) | `Option<jiff DateTime>` | `None` |
| `share(window, cx, Share)` (text, link, files) | `ShareOutcome` (`Shared { target }`: iOS's activity type, Android's component, Windows' app name; `Copied`, `Dismissed`) | `Dismissed` |
| `pick_files(window, cx, FilePick)` / `pick_images(.., ImagePick)` | `Vec<PickedFile>` (`read(cx)` for bytes) | empty |
| `save_file(window, cx, SaveFile)` (bytes, `PathFilter`s) | `Option<SavedFile>` | `None` |
| `pick_colour(window, cx, ColourPick)` | `Option<Hsla>` | `None` |
| `route(Item)` | `Native`, `Fallback` or `Unsupported` here, now | — |

Each call returns a GPUI `Task<Result<_, Error>>` and answers once. `Error` ([error.rs](../plugins/system/src/error.rs)):
`Busy` (one presentation at a time), `Unavailable { reason }` (an `Unsupported` route, no portal), `NeedsUserActivation`
(web), `NoWindow` (a fallback in a window whose root is not a widgets `Root`), `Invalid { reason }` (a date pick's
`min` after its `max`, datetimepicker's rule), `Os(text)`. Options structs and enums
are `#[non_exhaustive]`: build them with `new` and the builders. File filters are GPUI's `PathFilter` (patch 0128,
[os-dialogs.md](os-dialogs.md)). Snapshot: [api/parallax-system.txt](../api/parallax-system.txt).

## How it works

| Piece | What it does |
|---|---|
| [route.rs](../plugins/system/src/route.rs) | `ROUTES`: item × target × probe → route, one const table; per target in [system-routes.md](system-routes.md) |
| [pending.rs](../plugins/system/src/pending.rs) | the presentation slot: `Idle → Presenting(token) → Done / Cancelled / Failed`; a second call is `Busy`. A presentation always ends: its window closing cancels it, and whatever shows it owns a `Guard` whose drop cancels it (a fallback dialog the app closes); macOS's delegates live in the slot until it ends A thread-local, because Android's and iOS's answers arrive through JNI and Objective-C callbacks |
| [native.rs](../plugins/system/src/native.rs) | per target, the module that shows each item natively, every one with the same signature; [unsupported.rs](../plugins/system/src/unsupported.rs) for an item a target has none for |
| [fallback.rs](../plugins/system/src/fallback.rs) | the widgets stand-ins: `Dialog` alert and sheet, `ContextMenu` at a point (a `RootPlugin` overlay, GPUI Kit's native_menu fallback), a `MenuBar` row of `DropdownMenu`s, `Calendar` then `TimeField`, a share sheet with Copy (and Email through the portal on Linux) |
| `init` | where the alert route is `Fallback`, `cx.set_prompt_builder` so GPUI's own `window.prompt` shows the widgets' alert too (Linux, the web) |

The date picker shows one widget per dialog (DateTime is the day, then the time, as Android chains its dialogs): GPUI's
accessibility tree takes one active descendant per frame, and a calendar and a time field each claim one.

Native code for Android and iOS goes in `android/java/io/github/xuckless/parallax/system/` and `ios/` (Swift
module `parallax_system`), declared in `[package.metadata.parallax]`. Android:
[system-android.md](system-android.md); iOS: [system-ios.md](system-ios.md).

## Checks

[system-checks.md](system-checks.md): the example's table on GPUI's test platform and per target.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
