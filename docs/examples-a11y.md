# hello's accessibility screen

The **Accessibility** button, last on hello's main screen so nothing above it moves for the
[smoke and trace scripts](examples-run.md), opens a screen with one of each control a screen reader has to read and
drive: [a11y.rs](../examples/hello/src/a11y.rs). **Back** returns to the main screen. It works by touch, mouse and
keyboard (Tab and Shift-Tab move focus) on every target, and with a screen reader where the target has an adapter.

| Id | What it is |
|---|---|
| `a11y-open` | the entry button on the main screen |
| `a11y-screen`, `a11y-back`, `a11y-title` | the scrolling screen, Back, the level-1 heading |
| `a11y-controls`, `a11y-text`, `a11y-image-heading`, `a11y-list-heading` | level-2 headings |
| `a11y-increment`, `a11y-counter` | "Add one" and the polite live counter it changes |
| `a11y-checkbox`, `a11y-switch`, `a11y-slider` | a check box, a switch, a 0–100 slider in steps of 10 |
| `Name` | a text field: its id, label and placeholder are all `Name` (parallax-widgets' [`TextField`](../crates/widgets/src/text_field.rs), [widgets-text-field.md](widgets-text-field.md)) |
| `a11y-image` | an image drawn as shapes, labelled |
| `a11y-list`, `a11y-row-1` … `a11y-row-60` | a list taller than its box, each row with its position and set size |
| `a11y-open-dialog`, `a11y-dialog`, `a11y-dialog-close` | a modal dialog; its Close button takes focus |

Every id is the element's GPUI id **and** its `accessibility_id` (AccessKit's `author_id`: UIA `AutomationId`, macOS
`AXIdentifier`, AT-SPI `AccessibleId`), so platform dumps can find each node by it. Ids are written out, never
`text!()`: its ids come from the source location and change with every edit. Plain strings draw the text; `aria_label`
names the node. A screen reader's `Click` reaches a control's `on_click` through GPUI's fallback, a mouse click at
the node's bounds.

## The expected tables

[a11y/expected.json](../examples/hello/a11y/expected.json) is the one source of truth for what every adapter must
expose: Android (uiautomator), iOS (idb), web (CDP), Linux (AT-SPI), Windows (UIA) and macOS map their dumps to it.
One row per line, so shell checks can grep it.

- `entry`, `nodes`: per node, AccessKit's `role` and `name` (label), `value`, `states` (AccessKit property names:
  `level` and `position_in_set` (both from 0, AccessKit's terms; hello passes ARIA's 1-based numbers,
  [patches 0091](../patches/0091-a11y-level-from-one.patch) and [0080](../patches/0080-a11y-aria-set-position.patch)),
  `toggled`, `numeric_value` and its range and step, `size_of_set` (on the
  list, where 0080 moves it), `modal`, `live`, `busy`, `description`, `scroll_y` and its min and max in physical
  pixels), its exact
  `actions`, and `parent`: the nearest ancestor with an id, or `window`. Mapping a role to each platform's name is the
  adapter's job.
- `actions`: `(id, action, data)` (`data`: `numeric_value` or `value`) sent on a fresh screen after the `given` actions, then the rows in `expect` (only
  the keys each names; `"present": false` means the node is gone) and the `focus`.
- Native views' nodes are not here: [examples/native-view](examples-native-view.md)'s graft table
  ([graft/tests.rs](../examples/native-view/src/graft/tests.rs)) checks its placeholder and grafted page.

To add a control: add it to a11y.rs with an id, add its row (and an action row if it acts), run the host test.

## Host test

[a11y/tests.rs](../examples/hello/src/a11y/tests.rs) runs on GPUI's test platform, through [crates/a11y-table](../crates/a11y-table/) (shared with the widgets checks, [widgets-checks.md](widgets-checks.md)), with a test screen reader
([patch 0073](../patches/0073-test-platform-a11y.patch): `simulate_a11y_activation`, `simulate_a11y_action`,
`a11y_tree_updates`). It opens hello, presses `entry`, checks every `nodes` row against the last tree update, then
replays each `actions` row on a fresh window:

```sh
cargo test -p hello a11y
```

The rows check AccessKit's `TreeUpdate`, not `Window::debug_a11y_tree_json`: the JSON dump leaves out
`author_id` and `modal`.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
