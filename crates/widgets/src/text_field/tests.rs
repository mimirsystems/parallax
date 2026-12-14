//! The field on GPUI's test platform (fixed-width glyphs): keys, the IME, mouse and touch in; text, selection,
//! events and the accessibility tree out. Every table has one named row per case.

use std::ops::Range;
use std::time::Duration;

use gpui::accesskit::{Node, Role};
use gpui::{
    Context, Entity, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PASSWORD_MASKING_CHARACTER, Pixels, Point, Render, Subscription, TestAppContext,
    TextInputConfiguration, TouchEvent, TouchId, TouchPhase, VisualTestContext, Window, div, point,
    prelude::*, px,
};
use parallax_ext::text_selection::{Selection, TextLayout as _, TextSelection};
use parallax_platform::behaviour::MaxLengthEnforcement::{
    self, Enforced, TruncateAfterCompositionEnds,
};
use parallax_platform::{Target, behaviour::behaviour};

mod behaviour;
mod keys;
mod touch_scroll;

use super::{Editing, EntityInputHandler as _, MaskPattern, MaxLength, TextField, TextFieldEvent};
use parallax_ext::text_formatter::TextEditingValue;

/// A mask's byte-length correction can land inside a multi-byte separator; the caret is pulled back to a boundary so
/// the next edit can slice there (before, it panicked on `replace_range`).
#[test]
fn a_masked_caret_lands_on_a_character_boundary() {
    let mask = MaskPattern::new("99年99月");
    let old = TextEditingValue {
        text: "12".into(),
        selection: Selection::collapsed(0),
        composing: None,
    };
    let new = TextEditingValue {
        text: "912".into(),
        selection: Selection::collapsed(1),
        composing: None,
    };
    let formatted = super::format(&mask, None, old, new);
    assert_eq!(formatted.text, "91年2");
    assert!(
        formatted.text.is_char_boundary(formatted.selection.extent),
        "caret {} is inside a separator",
        formatted.selection.extent
    );
    assert_eq!(formatted.selection.extent, 2);
}

/// One field in a window, and every event it emitted.
struct Form {
    field: Entity<TextField>,
    events: Vec<TextFieldEvent>,
    _events: Subscription,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(400.)).child(self.field.clone())
    }
}

/// Opens `field` (built from a fresh field) in a window, focused when it can be, with Linux's keys bound over the
/// host's: the key steps in these tables are Linux's (`ctrl-a` selects all, `home` goes to the line start), so the
/// rows pass on every host. Each family's own keys are tested in `keys.rs`.
fn open(
    cx: &mut TestAppContext,
    build: impl FnOnce(TextField) -> TextField + 'static,
) -> (Entity<Form>, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::test_support::init_with_theme(cx);
        // Bound after the host's, so these win where both bind a keystroke.
        super::keys::bind(super::keys::Family::Linux, cx);
    });
    let (form, cx) = cx.add_window_view(|_, cx| {
        let field = cx.new(|cx| build(TextField::new("field", cx)));
        let events = cx.subscribe(&field, |form: &mut Form, _, event: &TextFieldEvent, _| {
            form.events.push(event.clone())
        });
        Form {
            field,
            events: Vec::new(),
            _events: events,
        }
    });
    // An active window, as on a device: focus events reach the field only in one.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let field = form.read_with(cx, |form, _| form.field.clone());
    cx.update(|window, cx| {
        let focus = field.read(cx).focus_handle.clone();
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    (form, cx)
}

fn field(form: &Entity<Form>, cx: &mut VisualTestContext) -> Entity<TextField> {
    form.read_with(cx, |form, _| form.field.clone())
}

/// What the user does to a focused field.
#[derive(Clone)]
enum Step {
    /// Printable text, one key per character.
    Type(&'static str),
    /// Space-separated key chords (`backspace`, `left`, `ctrl-a`, `enter`).
    Keys(&'static str),
    /// The IME composes `text` over its marked range (or the selection).
    Compose(&'static str),
    /// The IME commits `text` over its marked range.
    Commit(&'static str),
    /// The IME ends its composition where it stands (Android's `finishComposingText`, macOS's `unmarkText`).
    Unmark,
    /// A screen reader's or IME's `setSelectedRange`, in UTF-16.
    SelectUtf16(Range<usize>),
    /// The app replaces the text.
    Set(&'static str),
}

fn run(form: &Entity<Form>, cx: &mut VisualTestContext, steps: &[Step]) {
    let field = field(form, cx);
    for step in steps {
        match step.clone() {
            Step::Type(text) => cx.simulate_input(text),
            Step::Keys(keys) => cx.simulate_keystrokes(keys),
            Step::Compose(text) => cx.update(|window, cx| {
                field.update(cx, |field, cx| {
                    field.replace_and_mark_text_in_range(None, text, None, window, cx)
                })
            }),
            Step::Commit(text) => cx.update(|window, cx| {
                field.update(cx, |field, cx| {
                    field.replace_text_in_range(None, text, window, cx)
                })
            }),
            Step::Unmark => {
                cx.update(|window, cx| field.update(cx, |field, cx| field.unmark_text(window, cx)))
            }
            Step::SelectUtf16(range) => cx.update(|window, cx| {
                field.update(cx, |field, cx| {
                    field.set_selected_text_range(range, window, cx)
                })
            }),
            Step::Set(text) => cx.update(|window, cx| {
                field.update(cx, |field, cx| field.set_text(text, window, cx))
            }),
        }
        cx.run_until_parked();
    }
}

fn with_max_length(
    characters: usize,
    enforcement: MaxLengthEnforcement,
) -> impl FnOnce(TextField) -> TextField {
    move |field| TextField {
        max_length: Some(MaxLength {
            characters,
            enforcement,
        }),
        ..field
    }
}

/// (row, field, steps, expected text, expected selection (base, extent)).
#[gpui::test]
fn editing_rows(cx: &mut TestAppContext) {
    use Step::{Commit, Compose, Keys, SelectUtf16, Set, Type, Unmark};
    type Build = Box<dyn FnOnce(TextField) -> TextField>;
    let plain = || -> Build { Box::new(|field| field) };
    type Row = (&'static str, Build, Vec<Step>, &'static str, (usize, usize));
    let rows: Vec<Row> = vec![
        (
            "typing inserts at the caret",
            plain(),
            vec![Type("abc")],
            "abc",
            (3, 3),
        ),
        (
            "backspace deletes the grapheme before the caret",
            plain(),
            vec![Type("ab👍🏽"), Keys("backspace")],
            "ab",
            (2, 2),
        ),
        (
            "left, then typing, inserts before the last grapheme",
            plain(),
            vec![Type("ac"), Keys("left"), Type("b")],
            "abc",
            (2, 2),
        ),
        (
            "home and delete remove the first grapheme",
            plain(),
            vec![Type("abc"), Keys("home delete")],
            "bc",
            (0, 0),
        ),
        (
            "select all then typing replaces everything",
            plain(),
            vec![Type("abc"), Keys("ctrl-a"), Type("x")],
            "x",
            (1, 1),
        ),
        (
            "a selection set in UTF-16 lands on byte offsets",
            plain(),
            vec![Type("é😀b"), SelectUtf16(1..3)],
            "é😀b",
            (2, 6),
        ),
        (
            "an IME composes, then commits over its marked text",
            plain(),
            vec![Type("a"), Compose("ni"), Compose("に"), Commit("日")],
            "a日",
            (4, 4),
        ),
        (
            "the app's text replaces the field's, the caret at its end",
            plain(),
            vec![
                Type("abc"),
                Keys("home"),
                Set("x
y"),
            ],
            "x y",
            (3, 3),
        ),
        (
            "a line break becomes a space in a single-line field",
            plain(),
            vec![Commit("a\nb")],
            "a b",
            (3, 3),
        ),
        (
            "a read-only field rejects typing, deletes and the IME",
            Box::new(|field: TextField| TextField {
                content: "abc".into(),
                ..field.editing(Editing::ReadOnly)
            }),
            vec![Type("x"), Keys("backspace"), Compose("y"), Commit("z")],
            "abc",
            (0, 0),
        ),
        (
            "a read-only field still selects",
            Box::new(|field: TextField| TextField {
                content: "abc".into(),
                ..field.editing(Editing::ReadOnly)
            }),
            vec![Keys("ctrl-a")],
            "abc",
            (0, 3),
        ),
        (
            "a disabled field takes no focus, so no keys",
            Box::new(|field: TextField| field.editing(Editing::Disabled)),
            vec![Type("x"), Keys("ctrl-a")],
            "",
            (0, 0),
        ),
        (
            "a disabled field refuses the IME and a selection",
            Box::new(|field: TextField| TextField {
                content: "abc".into(),
                ..field.editing(Editing::Disabled)
            }),
            vec![Commit("z"), SelectUtf16(0..2)],
            "abc",
            (0, 0),
        ),
        (
            "a mask formats what is typed",
            Box::new(|field: TextField| field.mask(MaskPattern::new("(999)999-9999"))),
            vec![Type("5551234567")],
            "(555)123-4567",
            (13, 13),
        ),
        (
            "a mask refuses a character it cannot hold",
            Box::new(|field: TextField| field.mask(MaskPattern::new("(999)999-9999"))),
            vec![Type("55a")],
            "(55",
            (3, 3),
        ),
        (
            "a number mask groups and normalizes full-width digits",
            Box::new(|field: TextField| field.mask(MaskPattern::number(Some(',')))),
            vec![Commit("１２３４５")],
            "12,345",
            (6, 6),
        ),
        (
            "a max length stops typing at the limit (enforced)",
            Box::new(with_max_length(3, Enforced)),
            vec![Type("abcde")],
            "abc",
            (3, 3),
        ),
        (
            "a max length counts graphemes",
            Box::new(with_max_length(2, Enforced)),
            vec![Type("a"), Commit("👍🏽b")],
            "a👍🏽",
            (9, 9),
        ),
        (
            "enforced: composing text is cut at the limit too",
            Box::new(with_max_length(3, Enforced)),
            vec![Type("ab"), Compose("cde")],
            "abc",
            (3, 3),
        ),
        (
            "truncate after composition ends: composing may pass the limit",
            Box::new(with_max_length(3, TruncateAfterCompositionEnds)),
            vec![Type("ab"), Compose("cde")],
            "abcde",
            (5, 5),
        ),
        (
            "truncate after composition ends: the commit is cut to the limit",
            Box::new(with_max_length(3, TruncateAfterCompositionEnds)),
            vec![Type("ab"), Compose("cde"), Commit("cde")],
            "abc",
            (3, 3),
        ),
        (
            "truncate after composition ends: unmarking cuts to the limit too",
            Box::new(with_max_length(3, TruncateAfterCompositionEnds)),
            vec![Type("ab"), Compose("cde"), Unmark],
            "abc",
            (3, 3),
        ),
        (
            "enforced: unmarking keeps the cut text",
            Box::new(with_max_length(3, Enforced)),
            vec![Type("ab"), Compose("cde"), Unmark],
            "abc",
            (3, 3),
        ),
        (
            "a mask formats composing text once it is unmarked",
            Box::new(|field: TextField| field.mask(MaskPattern::new("(999)999-9999"))),
            vec![Compose("5551"), Unmark],
            "(555)1",
            (6, 6),
        ),
        (
            "a secure field is one line: multi_line is not in effect, Enter breaks no line",
            Box::new(|field: TextField| {
                field
                    .multi_line(2, None, None)
                    .configuration(TextInputConfiguration {
                        secure: true,
                        ..TextInputConfiguration::default()
                    })
            }),
            vec![Type("a"), Keys("enter"), Commit("b\nc")],
            "ab c",
            (4, 4),
        ),
        (
            "unmarking with nothing to format leaves the text",
            plain(),
            vec![Type("a"), Compose("bc"), Unmark, Type("d")],
            "abcd",
            (4, 4),
        ),
    ];
    for (name, build, steps, text, (base, extent)) in rows {
        let (form, cx) = open(cx, build);
        run(&form, cx, &steps);
        let found =
            field(&form, cx).read_with(cx, |field, _| (field.content.clone(), field.selection));
        assert_eq!(
            found,
            (text.to_string(), Selection { base, extent }),
            "{name}"
        );
    }
}

/// Each target's max length enforcement (its behaviour row) cuts composing text to the limit once the IME unmarks
/// it, whether it was cut while composing (`Enforced`) or only now (`TruncateAfterCompositionEnds`).
#[gpui::test]
fn unmarking_applies_each_targets_max_length(cx: &mut TestAppContext) {
    use Step::{Compose, Type, Unmark};
    for target in [
        Target::Android,
        Target::Ios,
        Target::MacOs,
        Target::Windows,
        Target::Linux,
    ] {
        let enforcement = behaviour(Some(target)).expect("a row").max_length;
        let (form, cx) = open(cx, with_max_length(3, enforcement));
        run(&form, cx, &[Type("ab"), Compose("cde"), Unmark]);
        let found = field(&form, cx).read_with(cx, |field, _| {
            (field.content.clone(), field.selection, field.marked.clone())
        });
        assert_eq!(
            found,
            ("abc".to_string(), Selection::collapsed(3), None),
            "{target:?} ({enforcement:?})"
        );
    }
}

/// What `share` sent to the platform's share sheet: a `fn` global cannot capture, so the test's sheet writes here
/// (only `share_never_sends_secure_text` uses it).
static SHARED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn shared() -> std::sync::MutexGuard<'static, Vec<String>> {
    SHARED.lock().expect("no test panics while holding it")
}

/// Share sends the selection, never a secure field's, even one made secure while its toolbar was up.
#[gpui::test]
fn share_never_sends_secure_text(cx: &mut TestAppContext) {
    let rows = [
        ("a plain field shares its selection", false, vec!["secret"]),
        ("a secure field shares nothing", true, vec![]),
    ];
    for (name, secure, expected) in rows {
        shared().clear();
        let (form, cx) = open(cx, |field| field);
        cx.update(|_, cx| cx.set_global(super::ShareText(|text| shared().push(text.to_string()))));
        run(&form, cx, &[Step::Type("secret"), Step::Keys("ctrl-a")]);
        let field = field(&form, cx);
        cx.update(|window, cx| {
            field.update(cx, |field, cx| {
                field.set_secure(secure, window, cx);
                field.share(window, cx);
            })
        });
        let sent = shared().clone();
        assert_eq!(sent, expected, "{name}");
    }
}

/// (row, field, steps, expected events, by kind: changes and submits; selections are counted apart).
#[gpui::test]
fn event_rows(cx: &mut TestAppContext) {
    use Step::{Keys, Set, Type};
    type Build = Box<dyn FnOnce(TextField) -> TextField>;
    let rows: Vec<(&str, Build, Vec<Step>, Vec<TextFieldEvent>)> = vec![
        (
            "each typed character is a change",
            Box::new(|field| field),
            vec![Type("ab")],
            vec![TextFieldEvent::Change, TextFieldEvent::Change],
        ),
        (
            "enter submits",
            Box::new(|field| field),
            vec![Type("a"), Keys("enter")],
            vec![TextFieldEvent::Change, TextFieldEvent::Submit],
        ),
        (
            "a read-only field submits but never changes",
            Box::new(|field: TextField| field.editing(Editing::ReadOnly)),
            vec![Type("a"), Keys("enter")],
            vec![TextFieldEvent::Submit],
        ),
        (
            "the app's own text is no change",
            Box::new(|field| field),
            vec![Set("abc")],
            vec![],
        ),
        (
            "a refused edit is no change",
            Box::new(with_max_length(1, Enforced)),
            vec![Type("ab")],
            vec![TextFieldEvent::Change],
        ),
    ];
    for (name, build, steps, expected) in rows {
        let (form, cx) = open(cx, build);
        run(&form, cx, &steps);
        let events: Vec<TextFieldEvent> = form.read_with(cx, |form, _| {
            form.events
                .iter()
                .filter(|event| {
                    !matches!(
                        event,
                        TextFieldEvent::Select(_) | TextFieldEvent::Focus | TextFieldEvent::Blur
                    )
                })
                .cloned()
                .collect()
        });
        assert_eq!(events, expected, "{name}");
    }
}

/// The field's node in the last tree update.
fn node(cx: &mut VisualTestContext) -> Node {
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    nodes
        .into_iter()
        .find(|(_, node)| {
            matches!(
                node.role(),
                Role::TextInput | Role::MultilineTextInput | Role::PasswordInput
            )
        })
        .map(|(_, node)| node)
        .expect("the field's node")
}

/// (row, field, typed, role, label, placeholder, value, (read_only, disabled)).
#[gpui::test]
fn a11y_rows(cx: &mut TestAppContext) {
    type Build = Box<dyn FnOnce(TextField) -> TextField>;
    type Row = (
        &'static str,
        Build,
        &'static str,
        Role,
        Option<&'static str>,
        Option<&'static str>,
        String,
        (bool, bool),
    );
    let masked = |count| std::iter::repeat_n(PASSWORD_MASKING_CHARACTER, count).collect();
    let rows: Vec<Row> = vec![
        (
            "the placeholder is the node's placeholder, the label its name",
            Box::new(|field: TextField| field.label("Email").placeholder("you@example.com")),
            "",
            Role::TextInput,
            Some("Email"),
            Some("you@example.com"),
            String::new(),
            (false, false),
        ),
        (
            "typed text is the value",
            Box::new(|field: TextField| field.label("Name")),
            "Ada",
            Role::TextInput,
            Some("Name"),
            None,
            "Ada".into(),
            (false, false),
        ),
        (
            "a mask's shape is the placeholder",
            Box::new(|field: TextField| field.mask(MaskPattern::new("99-99"))),
            "",
            Role::TextInput,
            None,
            Some("__-__"),
            String::new(),
            (false, false),
        ),
        (
            "a secure field is a password input whose value is masked",
            Box::new(|field: TextField| {
                field.configuration(TextInputConfiguration {
                    secure: true,
                    ..TextInputConfiguration::default()
                })
            }),
            "hunter2",
            Role::PasswordInput,
            None,
            None,
            masked(7),
            (false, false),
        ),
        (
            "a read-only field says so",
            Box::new(|field: TextField| field.editing(Editing::ReadOnly)),
            "",
            Role::TextInput,
            None,
            None,
            String::new(),
            (true, false),
        ),
        (
            "a disabled field says so",
            Box::new(|field: TextField| field.editing(Editing::Disabled)),
            "",
            Role::TextInput,
            None,
            None,
            String::new(),
            (false, true),
        ),
    ];
    for (name, build, typed, role, label, placeholder, value, flags) in rows {
        let (form, cx) = open(cx, build);
        cx.simulate_a11y_activation();
        if !typed.is_empty() {
            run(&form, cx, &[Step::Type(typed)]);
        }
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let node = node(cx);
        assert_eq!(
            (
                node.role(),
                node.label(),
                node.placeholder(),
                node.value().unwrap_or_default(),
                (node.is_read_only(), node.is_disabled()),
            ),
            (role, label, placeholder, value.as_str(), flags),
            "{name}"
        );
    }
}

/// A secure field draws one mask per character and copies nothing.
#[gpui::test]
fn a_secure_field_draws_masks_and_copies_nothing(cx: &mut TestAppContext) {
    let (form, cx) = open(cx, |field| {
        field.configuration(TextInputConfiguration {
            secure: true,
            ..TextInputConfiguration::default()
        })
    });
    run(&form, cx, &[Step::Type("pässword"), Step::Keys("ctrl-a")]);
    let field = field(&form, cx);
    let drawn = field.read_with(cx, |field, _| {
        field.last_layout.as_ref().map(|shaped| shaped.text())
    });
    let masked: String = std::iter::repeat_n(PASSWORD_MASKING_CHARACTER, 8).collect();
    assert_eq!(drawn, Some(masked));
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("before".into()));
    cx.update(|window, cx| field.update(cx, |field, cx| field.copy(window, cx)));
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        Some("before".into())
    );
}

/// One mouse event at a text offset: down with a click count (and shift), a pressed move, or up.
#[derive(Clone, Copy)]
enum Mouse {
    Down(usize, usize, bool),
    Drag(usize),
    Up(usize),
}

fn click(offset: usize, count: usize) -> [Mouse; 2] {
    [Mouse::Down(offset, count, false), Mouse::Up(offset)]
}

/// Where `offset` sits in the drawn `field`: on its caret, mid-line.
fn at(field: &Entity<TextField>, cx: &mut VisualTestContext, offset: usize) -> Point<Pixels> {
    field.read_with(cx, |field, _| {
        let caret = field
            .layout()
            .caret_rect(offset, parallax_ext::text_selection::Affinity::Downstream);
        point(caret.left(), caret.center().y)
    })
}

/// The host desktop's row of the behaviour table, under real mouse dispatch: clicks, multi-clicks, drags and
/// shift-clicks select as Flutter's desktop rules say. (Moved from examples/hello.)
#[gpui::test]
fn mouse_selects_by_the_desktop_row(cx: &mut TestAppContext) {
    use Mouse::{Down, Drag, Up};
    // (Flutter behaviour, mouse events, expected selection)
    let rows: [(&str, Vec<Mouse>, (usize, usize)); 6] = [
        (
            "a click places the caret on tap down",
            click(5, 1).to_vec(),
            (5, 5),
        ),
        (
            "a double click selects the word",
            [click(5, 1), click(5, 2)].concat(),
            (4, 7),
        ),
        (
            "a triple click selects all of a single-line field",
            [click(5, 1), click(5, 2), click(5, 3)].concat(),
            (0, 11),
        ),
        (
            "a drag selects from where it started",
            vec![Down(4, 1, false), Drag(7), Drag(10), Up(10)],
            (4, 10),
        ),
        (
            "a double click and drag selects word by word",
            [&click(5, 1)[..], &[Down(5, 2, false), Drag(9), Up(9)]].concat(),
            (4, 11),
        ),
        (
            "a shift click extends the selection",
            [&click(3, 1)[..], &[Down(8, 1, true), Up(8)]].concat(),
            (3, 8),
        ),
    ];
    for (name, events, (base, extent)) in rows {
        cx.update(crate::test_support::init_with_theme);
        let (field, cx) = cx.add_window_view(|_, cx| TextField {
            content: "abc def ghi".into(),
            ..TextField::new("field", cx)
        });
        cx.run_until_parked();
        let at = |cx: &mut VisualTestContext, offset| at(&field, cx, offset);
        for event in events {
            match event {
                Down(offset, click_count, shift) => {
                    let position = at(cx, offset);
                    cx.simulate_event(MouseDownEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers: Modifiers {
                            shift,
                            ..Modifiers::default()
                        },
                        click_count,
                        first_mouse: false,
                    })
                }
                Drag(offset) => {
                    let position = at(cx, offset);
                    cx.simulate_event(MouseMoveEvent {
                        position,
                        pressed_button: Some(MouseButton::Left),
                        modifiers: Modifiers::default(),
                    })
                }
                Up(offset) => {
                    let position = at(cx, offset);
                    cx.simulate_event(MouseUpEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    })
                }
            }
        }
        let found = field.read_with(cx, |field, _| field.selection);
        assert_eq!(found, Selection { base, extent }, "{name}");
    }
}

/// A triple click past the end of a text area ending in a wide character selects its last paragraph or line
/// (`_moveToTextBoundary` steps one byte back, inside the "é"): one row per desktop target's triple-click
/// boundary, and an obscured one.
#[gpui::test]
fn triple_click_past_a_wide_last_character(cx: &mut TestAppContext) {
    let rows = [
        ("windows: the paragraph", Target::Windows, false, (3, 8)),
        ("macos: the paragraph", Target::MacOs, false, (3, 8)),
        ("linux: the line", Target::Linux, false, (3, 8)),
        // A secure field is one line whatever `multi_line` said (Flutter's `obscureText` ⇒ `maxLines == 1`): a
        // triple click selects all of it on every target.
        ("linux, secure: all of it", Target::Linux, true, (0, 8)),
        ("windows, secure: all of it", Target::Windows, true, (0, 8)),
    ];
    for (name, target, secure, (base, extent)) in rows {
        cx.update(crate::test_support::init_with_theme);
        let rules = behaviour(Some(target)).expect("a row");
        let (field, cx) = cx.add_window_view(|_, cx| TextField {
            content: "ab\ncafé".into(),
            selection_ui: TextSelection::for_behaviour(rules),
            ..TextField::new("field", cx)
                .multi_line(2, None, None)
                .configuration(TextInputConfiguration {
                    secure,
                    ..TextInputConfiguration::default()
                })
        });
        cx.run_until_parked();
        let end = at(&field, cx, 8);
        for click_count in 1..=3 {
            cx.simulate_event(MouseDownEvent {
                button: MouseButton::Left,
                position: end,
                modifiers: Modifiers::default(),
                click_count,
                first_mouse: false,
            });
            cx.simulate_event(MouseUpEvent {
                button: MouseButton::Left,
                position: end,
                modifiers: Modifiers::default(),
                click_count,
            });
        }
        let found = field.read_with(cx, |field, _| field.selection);
        assert_eq!(found, Selection { base, extent }, "{name}");
    }
}

/// A click on a disabled field neither focuses nor selects it.
#[gpui::test]
fn a_disabled_field_ignores_the_mouse(cx: &mut TestAppContext) {
    cx.update(crate::test_support::init_with_theme);
    let (field, cx) = cx.add_window_view(|_, cx| TextField {
        content: "abc def ghi".into(),
        ..TextField::new("field", cx).editing(Editing::Disabled)
    });
    cx.run_until_parked();
    let position = at(&field, cx, 5);
    cx.simulate_click(position, Modifiers::default());
    let (selection, focused) = cx.update(|window, cx| {
        let field = field.read(cx);
        (field.selection, field.focus_handle.is_focused(window))
    });
    assert_eq!((selection, focused), (Selection::default(), false));
}

/// One touch over the field, at text offsets: a tap, a press held past the long-press deadline, a horizontal drag
/// from one offset to another, or a vertical drag of some pixels from an offset.
#[derive(Clone, Copy)]
enum Touch {
    Tap(usize),
    Hold(usize),
    Drag(usize, usize),
    Vertical(usize, f32),
}

/// Two fields one above the other, as in hello's window: each listens to every touch drag.
struct TwoFields([Entity<TextField>; 2]);

impl Render for TwoFields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().children(self.0.clone())
    }
}

/// Android's row under real touch dispatch. (Moved from examples/hello.)
#[gpui::test]
fn touch_selects_by_the_android_row(cx: &mut TestAppContext) {
    use Touch::{Drag, Hold, Tap, Vertical};
    let android = behaviour(Some(Target::Android)).expect("Android has a row");
    // (Flutter behaviour, touches, expected selection)
    let rows: [(&str, Vec<Touch>, (usize, usize)); 5] = [
        ("a tap places the caret", vec![Tap(5)], (5, 5)),
        ("a long press selects the word", vec![Hold(5)], (4, 7)),
        (
            "a horizontal finger drag moves the caret in a focused field",
            vec![Tap(1), Drag(2, 9)],
            (9, 9),
        ),
        (
            "a finger drag does not start in an unfocused field",
            vec![Drag(2, 9)],
            (0, 0),
        ),
        (
            "a vertical drag is the pan's: the caret stays",
            vec![Tap(1), Vertical(2, 60.)],
            (1, 1),
        ),
    ];
    for (name, touches, (base, extent)) in rows {
        cx.update(crate::test_support::init_with_theme);
        let (fields, cx) = cx.add_window_view(|_, cx| {
            TwoFields([(); 2].map(|()| {
                cx.new(|cx| TextField {
                    content: "abc def ghi".into(),
                    selection_ui: TextSelection::for_behaviour(android),
                    ..TextField::new("field", cx)
                })
            }))
        });
        cx.run_until_parked();
        let [field, other] = fields.read_with(cx, |fields, _| fields.0.clone());
        let at = |cx: &mut VisualTestContext, offset| at(&field, cx, offset);
        for (id, touch) in touches.into_iter().enumerate() {
            // A frame apart, and each touch later than a double tap's interval after the last.
            let send = |cx: &mut VisualTestContext, phase, position| {
                cx.simulate_event(TouchEvent::new(TouchId(id as u64), phase, position));
                cx.executor().advance_clock(Duration::from_millis(16));
                cx.run_until_parked();
            };
            let (start, path): (_, Vec<Point<Pixels>>) = match touch {
                Tap(offset) | Hold(offset) => (at(cx, offset), Vec::new()),
                Drag(from, to) => {
                    let (from, to) = (at(cx, from), at(cx, to));
                    let steps = (1..=8).map(|step| from + (to - from) * (step as f32 / 8.));
                    (from, steps.collect())
                }
                Vertical(from, dy) => {
                    let from = at(cx, from);
                    (
                        from,
                        (1..=8)
                            .map(|step| from + point(px(0.), px(dy * step as f32 / 8.)))
                            .collect(),
                    )
                }
            };
            send(cx, TouchPhase::Started, start);
            if let Hold(_) = touch {
                cx.executor().advance_clock(Duration::from_millis(600));
                cx.run_until_parked();
            }
            for position in &path {
                send(cx, TouchPhase::Moved, *position);
            }
            send(cx, TouchPhase::Ended, path.last().copied().unwrap_or(start));
            cx.executor().advance_clock(Duration::from_millis(500));
            cx.run_until_parked();
        }
        let found = field.read_with(cx, |field, _| field.selection);
        assert_eq!(found, Selection { base, extent }, "{name}");
        let untouched = other.read_with(cx, |field, _| field.selection);
        assert_eq!(untouched, Selection::default(), "{name}: the other field");
    }
}

/// G8: the label's frame by progress. (name, t, size, top) for a 16 px label in a 56 px field with a 1 px border.
#[test]
fn the_label_moves_from_inside_to_the_border() {
    use super::label::label_frame;
    let rows = [
        ("at rest: centred in the field", 0., 16., 17.),
        ("floated: 12 px, centred on the border", 1., 12., -8.),
        ("half way", 0.5, 14., 4.5),
        ("overshoot clamps", 2., 12., -8.),
    ];
    for (name, t, size, top) in rows {
        let frame = label_frame(t, px(16.), px(56.), px(1.));
        assert_eq!(
            (f32::from(frame.size), f32::from(frame.top)),
            (size, top),
            "{name}"
        );
    }
}

/// G8: the floating label and the notch. The default look draws no label of its own (the field's name stays its
/// accessibility label); with `parts.field` the label rests inside an empty, unfocused field and floats to the border
/// once it is focused or filled, moving only while it moves; the notch widens its box by the padding on both sides and
/// takes its part style. (name, floating, notch, focused, text) → (the label's top, its width)
#[gpui::test]
fn the_label_floats_on_focus_or_text_and_the_notch_widens_it(cx: &mut TestAppContext) {
    use crate::{
        ActiveTheme as _,
        part_tokens::{FieldTokens, LabelPlacement},
    };
    // Width of "Name" is measured from the plain floating row.
    // (name, floating, notch, focused, text, Some(floated) when the label is drawn)
    type Row = (&'static str, bool, bool, bool, &'static str, Option<bool>);
    let rows: [Row; 6] = [
        ("default: none", false, false, true, "", None),
        (
            "resting: empty and not focused",
            true,
            false,
            false,
            "",
            Some(false),
        ),
        ("focused floats", true, false, true, "", Some(true)),
        ("filled floats", true, false, false, "Ada", Some(true)),
        ("notch, floated", true, true, true, "", Some(true)),
        (
            "notch without a label placement does nothing",
            false,
            true,
            true,
            "",
            None,
        ),
    ];
    let mut plain_width = None;
    for (name, floating, notch, focused, text, floated) in rows {
        let (form, cx) = open(cx, |f| f.label("Name"));
        cx.update(|window, cx| {
            let mut theme = cx.theme().clone();
            theme.parts.field = FieldTokens {
                label: if floating {
                    LabelPlacement::Floating { notch }
                } else {
                    LabelPlacement::None
                },
            };
            theme.set(cx);
            if !focused {
                window.blur(cx);
            }
            window.draw(cx).clear(cx);
        });
        let field = field(&form, cx);
        if !text.is_empty() {
            cx.update(|window, cx| field.update(cx, |f, cx| f.set_text(text, window, cx)));
        }
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let label = cx.debug_bounds("floating-label");
        assert_eq!(label.is_some(), floated.is_some(), "{name}");
        let Some(label) = label else { continue };
        assert_eq!(
            label.top() < px(0.),
            floated == Some(true),
            "{name}: top {:?}",
            label.top()
        );
        assert!(
            !field.read_with(cx, |f, _| f.floated.motion.is_animating()),
            "{name}: it asks for no frames once it rests"
        );
        match notch {
            false => plain_width = Some(label.size.width),
            true => assert_eq!(
                label.size.width,
                plain_width.expect("the plain row ran") + px(8.),
                "{name}"
            ),
        }
    }
}

/// G8: focusing starts the label moving (frames while it moves).
#[gpui::test]
fn the_label_asks_for_frames_while_it_floats(cx: &mut TestAppContext) {
    use crate::{
        ActiveTheme as _,
        part_tokens::{FieldTokens, LabelPlacement},
    };
    let (form, cx) = open(cx, |f| f.label("Name"));
    cx.update(|window, cx| {
        let mut theme = cx.theme().clone();
        theme.parts.field = FieldTokens {
            label: LabelPlacement::Floating { notch: false },
        };
        theme.set(cx);
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    let field = field(&form, cx);
    cx.update(|window, cx| {
        let focus = field.read(cx).focus_handle.clone();
        window.focus(&focus, cx);
        window.draw(cx).clear(cx);
    });
    assert!(
        field.read_with(cx, |f, _| f.floated.motion.is_animating()),
        "focus starts the float"
    );
}
