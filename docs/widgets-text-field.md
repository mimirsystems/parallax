# Text field and text area

[`parallax::widgets::text_field::TextField`](../crates/widgets/src/text_field.rs) is a single-line field, or a
multi-line text area with `multi_line(min_rows, max_rows, submit)`. It runs GPUI's `EntityInputHandler` (IME
composition, UTF-16 ranges), Flutter's per-platform keys ([widgets-text-keys.md](widgets-text-keys.md)), undo
history and selection gestures and overlay ([text-selection.md](text-selection.md); iOS keeps UIKit's,
[ios-text-selection.md](ios-text-selection.md)), and a screen reader's reading and editing ([a11y-core.md](a11y-core.md)).

```rust
use parallax::widgets::text_field::{Chord, TextField, TextFieldEvent, TextFieldPart};

let email = cx.new(|cx| TextField::new("email", cx).label("Email").description("We reply here").required(true));
let notes = cx.new(|cx| TextField::new("notes", cx).label("Notes").multi_line(3, Some(6), Some(Chord::Secondary)));
cx.subscribe(&email, |_, field, event: &TextFieldEvent, cx| { /* Change, Submit, Select, Focus, Blur */ }).detach();
```

| Builder / setter | What it does |
|---|---|
| `label`, `placeholder`, `description` | accessible name; dimmed text while empty (AccessKit `placeholder`); helper text under the field (`description`) |
| `invalid(msg)` / `set_invalid(Option)`, `required` | danger outline, the message in the helper's place (fades in), AccessKit `invalid`; `required` |
| `configuration` / `set_configuration`, `set_secure` | keyboard, autofill, IME action; `secure` draws it masked (a reveal button flips it) and makes it one line (`multi_line` waits until it is plain again, as Flutter allows no multi-line obscured field) |
| `editing` / `set_editing` | `Editable`, `ReadOnly` (focus, select, copy) or `Disabled` (no focus or input) |
| `multi_line(min, max, submit)` | wraps; grows from `min` to `max` rows (`None`: no bound), then scrolls; its first line sits where a one-line field's text does; Enter breaks the line, the `submit` chord submits |
| `max_length`, `mask`, `leading`, `trailing` | Flutter's length formatter; gpui-base's `MaskPattern`; slots before and after the text |
| `text`, `set_text`, `selection`, `set_selection`, `focus` | read and set the value (an undo step, no `Change`), the selection (clamped), focus plus the keyboard |

A single-line field submits on every Enter chord; a multi-line one inserts a line break unless the chord is its
`submit` (`Chord::Secondary` is Cmd+Enter on Apple hosts, Ctrl+Enter elsewhere). A single-line field turns pasted
line breaks into spaces; a multi-line one keeps them (`\r\n` → `\n`). How it scrolls inside itself and above the
on-screen keyboard: [widgets-text-field-scrolling.md](widgets-text-field-scrolling.md).

## Text, offsets and formatting

Offsets are UTF-8 bytes, converted to UTF-16 for the IME. The caret only stands on a grapheme cluster's edge:
character keys step by cluster, paragraph keys step over one character (never one byte), and a point the shaper maps
inside a cluster (a combining mark, an emoji sequence) snaps to its start. The mask and the max length format every
value change, one where the IME only ends its composition too (`unmark_text`: Android's `finishComposingText`,
macOS's `unmarkText`), as Flutter's formatters do. A secure field never copies, cuts or shares its text.

## Styling and motion

The contract is [widgets-styling.md](widgets-styling.md)'s. `Styled` on the field sets the root box (the field plus
its helper text: width, margin, alignment). Parts (`part(TextFieldPart::…, |s| …)`, `part_state(part, state, …)`):

| Part | Takes |
|---|---|
| `Field` | the bordered box: fill, border, radius, padding, height |
| `Input`, `Leading`, `Trailing` | the text area's and slots' boxes |
| `Placeholder` | its text colour |
| `Caret`, `Selection` | background (the caret's colour, the highlight) and, for the caret, width |
| `HelperText`, `ErrorText` | the lines under the field |

States (the shared `State`, in its order): `Focused`, `FocusVisible`, `Invalid`, `ReadOnly`, `Disabled`. Motion
(`motion(|m| …)`, `TextFieldMotion::from_theme`; applied each render, the field being a long-lived view): `focus_ring` (the outline's colour, default `motion.hover`), `error` (the error
outline and message, `motion.open`), `caret_blink` (`motion.caret_blink`: gpui-base's `CursorBlink`, 500 ms, steady
for 300 ms after each edit or move; `CursorBlink::Steady` for none). Reduce motion makes the transitions instant
(parallax-motion) but, as in Flutter, iOS and Android, does not stop the blink.

## Look

Every value is a theme token ([look.rs](../crates/widgets/src/text_field/look.rs)): fill and text
`background` / `foreground` (`muted` when disabled), placeholder and helper `muted_foreground`, caret and handles
`primary`, selection `selection`, outline `input` / `ring` focused / `danger` invalid, toolbar `primary`. The least
height is the medium control's or the touch-target minimum, whichever is larger; the helper text is the small
control's size.

## Tests

`cargo test -p parallax-widgets text_field`: [tests.rs](../crates/widgets/src/text_field/tests.rs) (editing, events,
a11y, mouse and touch selection), [tests/keys.rs](../crates/widgets/src/text_field/tests/keys.rs) (every binding on
every host family; paragraph keys beside wide characters; every unit in five scripts keeps grapheme
boundaries), [tests/behaviour.rs](../crates/widgets/src/text_field/tests/behaviour.rs) (scrolling, focus,
invalid, secure, blink, touch height, scroll into view above the keyboard, multi-line rows, styles and motion),
`undo::tests` (Flutter's undo cases) and `blink_cursor::tests` (gpui-base's). The demo's Text field screen and its
check rows: [widgets-checks.md](widgets-checks.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
