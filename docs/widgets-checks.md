# Widget checks

Every widget works by keyboard, touch, mouse and screen reader on every target. One table, [examples/widgets/a11y/expected.json](../examples/widgets/a11y/expected.json), drives two runs
of [examples/widgets](examples-widgets.md):

- **Host** ([checks.rs](../examples/widgets/src/checks.rs), `cargo test -p widgets`): GPUI's test platform plays
  mouse, touchscreen, keyboard and screen reader (patch 0073); every property of every row is checked through
  [crates/a11y-table](../crates/a11y-table/) (shared with hello's table, [examples-a11y.md](examples-a11y.md)). It
  also fails when a widget lacks a row for one of the four input kinds, or a screen has no node rows, or a screen
  still asks for frames 1 s after it opened, or paints at presents unless it is in `ALWAYS_ANIMATING` (the one screen
  that never rests, feedback's spinners, indeterminate bar and skeletons: it paints at each present and asks for no
  frames, [widgets-feedback.md](widgets-feedback.md)).
- **Per target** ([widgets-checks.sh](../scripts/widgets-checks.sh) sets up,
  [widgets_checks.py](../scripts/widgets_checks.py) replays): the target's own input tools, the screen reader's API.

## The table

- `nodes`: rows as hello's ([examples-a11y.md](examples-a11y.md#the-expected-tables)): `id`, `role`, `name`,
  `value`, `states` (AccessKit names: `toggled`, `expanded`, `selected`, `live`, …), `actions`, `parent`, or
  `"present": false`. `screen` is the tab whose screen shows it; rows without one show on every screen.
- `checks`: `{widget, input, name, screen, steps, expect, focus}`. `input` is `keyboard`, `mouse`, `touch` or
  `screen-reader`; `steps` run in order on a fresh window with `screen` open; then every `expect` row must hold and,
  if given, `focus` must be on that id: the node a screen reader is on, so a listbox's highlighted row (its active
  descendant), as every AccessKit adapter reports it (accesskit_consumer's `Tree::focus`). Steps:

| Step | Does |
|---|---|
| `["click", id]` | a left mouse click at the node's centre |
| `["tap", id]` | a finger down and up at the node's centre |
| `["key", "enter"]` | a key pressed and released (GPUI's syntax: `enter`, `space`, `tab`, `shift-tab`, `escape`, `backspace`, `f6`) |
| `["type", "ada"]` | lower-case text and spaces typed into the focused control as one batch (one `input text`, one Playwright `keyboard.type`): a type-ahead run goes in one step, inside its 500 ms window |
| `["settle"]` | wait for running motion to finish (an overlay's close fade): 1 s of frames on the host, 1 s on a target; put it after an input that closes something before asserting `"present": false` |
| `["a11y", id, "Click"]`, `["a11y", id, "SetValue", {"value": "ada"}]`, `["a11y", id, "CustomAction", {"label": "Archive"}]` | a screen reader's AccessKit action (a custom action: AT-SPI action by name, the web's labelled button) |
| `["shot", "rest"]` | the look screenshot ([looks-checks.md](looks-checks.md)): on a target a stable capture (shot-diff, Playwright's rule) and the nodes' bounds; on the host the window must stop asking for frames within 1 s |

**Adding a widget is one row per input kind plus its node rows** (and its screen, [examples-widgets.md](examples-widgets.md)).
A new step verb is a row in `STEPS` (checks.rs) and a method on each backend; a new key a row in `KEYS`; a new
role a row per API in `ROLES` (widgets_checks.py, with `<Role>/toggled` where an API names a toggled node apart),
else its rows fail with "add a ROLES row"; a value no run has shown yet is listed as unverified under the table.

## Per target

Commands, flags, what each target compares and skips, CI rows: [widgets-checks-targets.md](widgets-checks-targets.md).

## Not automated

Screen readers by ear (Orca, Narrator, NVDA, VoiceOver, TalkBack, readers in Chromium and Firefox), the macOS rows by
hand and the iPad by touch, keyboard and VoiceOver were owner checks; the owner dropped them
on 2026-12-09.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
