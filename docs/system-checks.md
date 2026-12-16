# System UI checks

[plugins/system/example](../plugins/system/example/src/lib.rs) has a button per item and mode; each result
shows in its live status node `system-status` (and the log) as `system: <item> <result>`. Its table,
[checks/expected.json](../plugins/system/example/checks/expected.json), drives the same checks everywhere, as
the widget table does ([widgets-checks.md](widgets-checks.md)).

## The table

`routes`: item × target → `native` / `fallback` / `unsupported`, equal to [route.rs](../plugins/system/src/route.rs)
(`the_check_table_has_these_routes` fails otherwise). `nodes`: the example's own nodes. `checks`: rows like the
widget table's plus `item` and `route`; a row runs on a target only where `routes[item][target]` is its route, and
`backends` limits it further (the portal's Email row is Linux's). Fallback rows cover keyboard, mouse, touch and
screen reader for every fallback item (a test checks it).

| Verb | Does |
|---|---|
| `settle`, `click`, `tap`, `key`, `type`, `a11y` | as the widget checks |
| `os` `<locator>` | waits until the OS UI is up: `alert:<title>` (Android, iOS, macOS, Windows), `label:<text>` (iOS: anything so labelled; `checked:<text>` that, with a check mark), `package:<name>`, `id:<resource-id>`, `text:<text>` (Android), `portal:<Method>[:<filter>]` (Linux), `<Type>[:<text>]` (macOS), `window:`, `menu:`, `menubar:` (Windows); `a \| b` is either (the UI differs per OS version) |
| `os-button` `accept` / `dismiss` / `<label>` | presses the OS UI's button; on Android also `id:<resource-id>` and any node reading `<label>` (a list or menu row, a file, a day), `a \| b` tries each; on Windows `click:<label>` clicks it by mouse; on an iPad `menubar:<label>` shows the menu bar (a swipe down) and presses that item |
| `back` | the system back (Android) |
| `hold` `<id>` | a touch held `HOLD_SECONDS` (1 s, past the 500 ms long press) on our node: Linux, Windows, Android, iOS, Chromium |
| `right-click` `<id>` | a right click on our node: Linux, Windows, macOS, the web's mouse |
| `result` `<line>` | the status node reads the line; `result-prefix` `<start>` where the OS names the rest (a photo picker's copy) |

The pointer verbs come from the drivers too: `hold` is WebDriverAgent's `touchAndHold` (idb's tap with
`--duration`) and uiautomator2's `longClick` (`input swipe` that stays put); on Windows, Linux and Chromium a touch
frame held that long. `right-click` is appium-mac2-driver's `rightClick` (CGEvents), Playwright's right-button click,
Weston's `BTN_RIGHT`, touch-inject's right button. A backend without one says why in `WHY_NOT` (Android's `input` and
idb have no mouse button; GPUI's long press is touch only, so macOS has no `hold`; Playwright's Firefox only taps).
The OS verbs are one `STEPS` row each in [widgets_checks.py](../scripts/widgets_checks.py), a method per backend.
Their rules are ported, not written ([appium ledger](../third_party/appium/PORTED.md)): Android's from Appium's
uiautomator2 `AlertHelpers.java` (title `.+:id/(alertTitle|alert_title|custom)$`, buttons `android:id/button<n>`,
button1 accepts) over `uiautomator dump`; iOS's from WebDriverAgent's `FBAlert.m` (an alert anywhere on screen,
accept the last button, dismiss the first, reversed for sheets; iOS 26's dump has no alert element, so its title
text and the buttons under it stand for one; a label is pressed anywhere on screen) over idb's `describe-all`. The web's: Playwright's `filechooser` and `download` events and init-script spies
([system-web.md](system-web.md)); a row's `browsers` limits it to engines, and `routes` may name `web-chromium` or
`web-firefox` where a probe answers apart. macOS (`ax`, owner-run: it needs a GUI session) ports appium-mac2-driver's
element types (`Sheet`, `Dialog`, `Popover`, `Menu`, `Window`, matched by AX role and subrole) and finds them in the
whole app, menus included; a locator is `<Type>[:<text>]` (`alert:` is a sheet or dialog), dismiss is Escape (mac2's
`macos: keys`), accept the last button (FBAlert's rule), a label presses that button or menu item
([system-macos.md](system-macos.md)). Windows: UI Automation from the desktop root, after Appium's NovaWindows
driver ([system-windows.md](system-windows.md#checks)).

## Linux: the portal mock

[portal-mock.py](../scripts/portal-mock.py) owns `org.freedesktop.portal.Desktop` on the checks' private session bus
and answers FileChooser `OpenFile`/`SaveFile` and Email `ComposeEmail`: it logs each request (title, options,
filters) and answers when the row's `os-button` says (`accept` returns a file in its folder). Written for Parallax:
xdg-desktop-portal's test backend is LGPL, reference only. Never run on a desktop session.

## Running

```sh
cargo test -p system-example                     # the table on GPUI's test platform (fallback rows)
scripts/widgets-checks.sh --app system wayland   # or x11, windows, android, ios, macos, web (widgets-checks-targets.md)
```

`--app system` swaps the demo for the example (an app row in [widgets-checks.sh](../scripts/widgets-checks.sh));
output goes to `target/widgets-checks/system-<target>/`. Locally on a desktop, the whole script runs in a
container, as [widgets-checks-targets.md](widgets-checks-targets.md) says: Weston's build dependencies, Xwayland,
at-spi2-core and python3-pyatspi; the checkout (and the `build/` it links to) at its own path, `target/` on a volume of
its own, the host's rustup and cargo mounted; `--pid=host --network=host --userns=keep-id`, `--security-opt
label=disable` on SELinux hosts. Its `/tmp` is its own, with a `/tmp/.X11-unix` made in it: Xwayland's lock and socket
stay in the container, and the shared network namespace makes it skip every display the desktop holds (their abstract
sockets are taken). CI:
the `system-*` jobs ([ci-tiers.md](ci-tiers.md#plugins)).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
