# System UI on the web

[web.rs](../plugins/system/src/web.rs) is `parallax-system`'s web backend ([system.md](system.md)):
the browser's own pickers and share sheet, behind the routes of [system-routes.md](system-routes.md).

| Item | The browser's UI | Port source |
|---|---|---|
| `pick_files`, `pick_images` | a hidden `<input type=file>` with `accept` (file_selector's rule: `.ext`, MIME types and wildcards) and `multiple`, clicked; `change` answers its `File`s (`FileSource::Web`), `cancel` an empty list | flutter/packages `file_selector_web` ([ledger](../third_party/flutter/PORTED.md)) |
| `save_file` | `showSaveFilePicker` (Chromium) with the filters as `types`, then `createWritable`, `write`, `close`; elsewhere a Blob's `<a download>` (`SavedFile.path` is `None`: the page never learns where) | rfd's web backend ([ledger](../third_party/rfd/PORTED.md)) |
| `pick_date`, `pick_colour` | a hidden `<input type=date/time/datetime-local/color>` holding the value, `min`, `max` and `step` (the minute interval), and `showPicker()`; `change` answers. The colour input is opaque | glue (MDN): no port source draws it |
| `share` | `navigator.canShare`, then `navigator.share({text, url})`; `AbortError` is `Dismissed`; what `canShare` refuses gets the widgets' share sheet | `share_plus_web` ([ledger](../third_party/plus-plugins/PORTED.md)) |

**User activation.** Every browser call runs synchronously inside the item's call, which an app makes from its input
handler (a click or a key); the returned task only awaits the browser's promise. A refusal (`NotAllowedError`, or
`navigator.userActivation.isActive` false before a file input's `click()`, which otherwise does nothing) answers
`Error::NeedsUserActivation`. Safari's shorter activation is an owner check on the iPad.

**Ending a picker.** File inputs fire `change` or `cancel`. Date and colour inputs fire no `cancel` when the person
closes the picker unchanged, so their presentation also ends (`None`) at the page's next pointer or key press: while
the picker is open the page gets none.

**Probes.** `route(Item::PickDate | Item::PickColour)` is `Native` where inputs have `showPicker()` (Chromium,
Firefox, recent Safari), `route(Item::Share)` where `navigator.share` exists (not Firefox or Chromium on desktop
Linux); otherwise the widgets' fallbacks. A `Share` with files answers `Unavailable` on the web (a page has no paths).

## Checks

The example's web rows ([checks/expected.json](../plugins/system/example/checks/expected.json), `"backends":
["web"]`) run in Chromium and Firefox through [widgets-web.mjs](../scripts/widgets-web.mjs) ([system-checks.md](system-checks.md)):

| Locator (`os`) | How it is seen | `os-button` |
|---|---|---|
| `filechooser:<accept>` | Playwright's `filechooser` event, its input's `accept` compared | `accept` sets `picked.txt`, `dismiss` sets none |
| `download:<name>` | Playwright's `download` event | — |
| `spy:<call>[:<type>]` | an init script's spy in place of `showPicker`, `navigator.share`, `showSaveFilePicker` (no driver reaches their UI); it fails the row when the call had no user activation | a value for a picker's input, `accept`, or `dismiss` |

Chromium gets all three spies (headless Chromium on Linux has no share), Firefox only `showPicker`: its share rows
are the fallback's and its save is the `<a download>` (rows' `browsers`). The table's `routes` name `web-chromium`
and `web-firefox` where a probe answers apart.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
