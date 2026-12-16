# Text field keys

One table, [`KEYS`](../crates/widgets/src/text_field/keys.rs): (hosts, keystroke, command), ported from Flutter's
`DefaultTextEditingShortcuts` (the oracle for every platform). The host family comes from the OS the app follows
(`App::platform_info().os`): macOS and iOS (an iPad's hardware keyboard) are `Apple`; Android, Linux and Windows
have their own rows. A browser takes its host OS's row, as Flutter's web does, so Chrome on a Mac uses Cmd. Bind
another key: a row. The commands are a public action, `text_field::Command` (with `Unit`), so an app's Edit menu
dispatches the field's own `Cut`, `Copy`, `Paste`, `Undo`, `Redo` and `SelectAll`. Every row is driven through the test platform on every family it names
([tests/keys.rs](../crates/widgets/src/text_field/tests/keys.rs)).

| Command (Flutter intent) | Apple (macOS, iPadOS) | Android, Linux, Windows |
|---|---|---|
| move by character / line | ←, →, ↑, ↓; Ctrl+B, F, P, N | ←, →, ↑, ↓ |
| move by word | Option+← / → | Ctrl+← / → |
| line start / end | Cmd+← / →, Ctrl+A / E, Option+↑ / ↓ | Home / End, Alt+← / → |
| document start / end | Cmd+↑ / ↓ | Ctrl+Home / End, Alt+↑ / ↓ |
| page up / down | (scrolls, caret stays) Page Up / Down | Page Up / Down |
| extend (Shift +) | Shift+arrows; Option+Shift word / paragraph (stops at the base); Cmd+Shift line / document (expands); Shift+Home / End (document) | Shift+arrows, Ctrl+Shift word, Ctrl+Shift+↑ / ↓ paragraph, Shift+Home / End, Ctrl+Shift+Home / End, Alt+Shift line / document, Shift+Page Up / Down |
| delete character | Backspace, Delete (fn+Backspace), Ctrl+H, Ctrl+D | Backspace, Delete |
| delete word | Option+Backspace / Delete | Ctrl+Backspace / Delete |
| delete to line start / end | Cmd+Backspace / Delete; Ctrl+K (to paragraph end; at its end, just the line break, as NSTextView) | Alt+Backspace / Delete |
| transpose | Ctrl+T | — |
| select all, cut, copy, paste | Cmd+A, X, C, V | Ctrl+A, X, C, V; Shift+Delete, Ctrl+Insert, Shift+Insert |
| undo, redo | Cmd+Z, Cmd+Shift+Z | Ctrl+Z, Ctrl+Shift+Z; Ctrl+Y (Linux, Windows) |
| Enter, Shift+Enter, Cmd/Ctrl+Enter | submit (single line); line break or the chosen submit (multi-line) | same |

Rules from Flutter: Shift does not change a delete; a character move with a selection collapses it to that side;
Up and Down keep their column across a run and go to the text's start or end past the first or last line; word
moves in a password field go to the line's edge; macOS Home / End scroll without moving the caret.

Not stolen from the browser: only editing keys are bound, as a browser's own text box takes them; Ctrl+T, Ctrl+N
and Ctrl+P are bound on Apple hosts only, where the browser's own shortcuts use Cmd. Dropped from Flutter: Linux's
numpad rows (GPUI names no numpad keys), `continuesAtWrap` (Home / End at a soft wrap on Android and Windows).

Composite widgets bind over the field: a combobox's ↑ / ↓ / Alt+↓ move its list (context
`Combobox > TextField`, bound after the field's keys, [combobox_root.rs](../crates/widgets/src/combobox_root.rs)).

## Undo

Flutter's `UndoHistory` ([undo.rs](../crates/widgets/src/text_field/undo.rs)): changes within 500 ms are one step;
composing text is not history except on Android (Gboard composes whole words; the behaviour table's `composing_undo`), where the composing range is
dropped; selection-only changes are no step; `set_text` is one. Undo during an open 500 ms window restores the
value before it.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
