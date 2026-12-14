//! Specs in, code and errors out. The emitters' text is compared only where the two ends of the wire must agree: the
//! order of a kind's props, events and commands, and what reads each type.

#![allow(clippy::unwrap_used, clippy::panic)] // tests may unwrap (AGENTS.md, Errors)

use super::*;

/// `generate_inlay_code` over one spec file, in a directory named after the test.
fn generate(test: &str, spec: &str) -> Result<Vec<GeneratedFile>, Error> {
    let name = format!(
        "parallax-inlay-code-generator-{test}-{}",
        std::process::id()
    );
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("spec.toml"), spec).unwrap();
    let files = generate_inlay_code(&dir, "parallax-test", Some("com.example.test"));
    std::fs::remove_dir_all(&dir).unwrap();
    files
}

/// Its keys before the tables; a row's own come after, where TOML still takes them.
const VIEW: &str = r#"
kind = "thing"
doc = "A thing."
constructor_props = []
pointer_input = "page_only"
pooled_views_made_ahead = 0
apple = true
android = true
"#;

/// A kind in a scrolling page: the page has a drag the view doesn't use, and the view keeps the ones it lives by.
fn shared(drags: &[spec::Axis]) -> spec::PointerInput {
    spec::PointerInput::SharedWithPage {
        drags_kept_by_view: drags.to_vec(),
    }
}

/// Every shipped view says who gets the pointer, once, with a written reason. This is the golden table: changing a
/// kind's `pointer_input` or `drags_kept_by_view` in its TOML fails here until the change is argued here too. Objects
/// have no view and take the `—` row. Add a kind: add its row.
#[test]
fn every_kind_declares_who_gets_its_pointer() {
    use spec::{Axis, Model, PointerInput, Shape};
    use std::collections::BTreeMap;

    #[rustfmt::skip]
    let rows: &[(&str, PointerInput, &str)] = &[
        ("button", shared(&[]), "a tap; the page scrolls by a drag"),
        ("color_picker_button", shared(&[]), "a tap; the page scrolls by a drag"),
        ("date_picker", shared(&[Axis::Vertical]), "a vertical drag turns the wheel"),
        ("menu_button", shared(&[]), "a tap; the page scrolls by a drag"),
        ("segmented_control", shared(&[Axis::Horizontal]), "a horizontal drag moves the selection"),
        ("slider", shared(&[Axis::Horizontal]), "a horizontal drag moves the thumb"),
        ("stepper", shared(&[]), "a tap; the page scrolls by a drag"),
        ("switch", shared(&[Axis::Horizontal]), "a horizontal drag flips it"),
        ("video_view", PointerInput::PageOnly, "a picture; the page has every gesture"),
        ("video_view_with_controls", shared(&[Axis::Horizontal]), "the scrubber drags sideways"),
        ("map_view", shared(&[Axis::Horizontal, Axis::Vertical]), "the map pans both ways"),
        ("camera_preview", PointerInput::PageOnly, "a picture; the page has every gesture"),
        ("pdf_view", shared(&[]), "its content answers as it scrolls; the page has the rest"),
        ("floating_action_button", shared(&[]), "a tap; the page scrolls by a drag"),
        ("tab_bar", shared(&[Axis::Horizontal]), "a horizontal drag moves between tabs"),
        ("toolbar", shared(&[]), "a tap; the page scrolls by a drag"),
        ("web_view", shared(&[]), "its content answers as it scrolls; the page has the rest"),
        ("pay_button", shared(&[]), "a tap; the page scrolls by a drag"),
    ];

    let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    // Published on its own, the crate has no sibling plugins: the workspace is where this invariant runs.
    let Ok(plugins) = std::fs::read_dir(&plugins) else {
        return;
    };
    let mut found = BTreeMap::new();
    for plugin in plugins {
        let inlays = plugin.unwrap().path().join("inlays");
        if !inlays.is_dir() {
            continue;
        }
        let model = Model::read(&inlays).unwrap();
        for kind in model.kinds {
            let Shape::View(view) = kind.shape else {
                continue;
            };
            assert!(
                found
                    .insert(kind.name.clone(), view.pointer_input.clone())
                    .is_none(),
                "two view kinds named {:?}",
                kind.name
            );
        }
    }
    for (name, expected, why) in rows {
        match found.remove(*name) {
            Some(actual) => assert_eq!(actual, *expected, "{name}: {why}"),
            None => panic!("no view kind named {name:?} under plugins/*/inlays"),
        }
    }
    assert!(
        found.is_empty(),
        "view kinds with no row: {:?}",
        found.keys().collect::<Vec<_>>()
    );
}

#[test]
fn an_error_names_the_file_and_the_key() {
    // (the key it names, what comes after `VIEW`)
    let rows = [
        ("props.Wide", "[props]\nWide = { bool = true }"),
        ("props.size", "[props]\nsize = { enum = \"Size\" }"),
        ("props.size", "[props]\nsize = { bool = true, i32 = 1 }"),
        ("props.tint", "[props]\ntint = { color = \"red\" }"),
        (
            "props.many",
            "[props]\nmany = { option = { option = \"bool\" } }",
        ),
        (
            "props.player",
            "[props]\nplayer = { native_object = \"player\" }",
        ),
        (
            "props.size",
            "[props]\nsize = { enum = \"Size\", default = \"huge\" }\n[enums]\nSize = [\"small\"]",
        ),
        (
            "props.size",
            "[props]\nsize = { enum = \"Size\" }\n[enums]\nSize = [\"small\"]",
        ),
        (
            "events.toggled.updates_prop",
            "[props]\non = { bool = true }\n[events]\ntoggled = { value = \"i32\", updates_prop = \"on\" }",
        ),
        (
            "events.toggled.value",
            "[events]\ntoggled = { value = \"boolean\" }",
        ),
        ("commands.Go", "[commands]\nGo = {}"),
        ("enums.Size", "[enums]\nSize = []"),
        ("enums.Size", "[enums]\nSize = [\"small\", \"small\"]"),
        ("enums.size", "[enums]\nsize = [\"small\"]"),
        ("records.Row", "[records.Row]"),
        ("records.Row.title", "[records.Row]\ntitle = \"text\""),
        ("records.Row", "[records.Row]\nrow = { option = \"Row\" }"),
        ("pooled_views_made_ahead", "max_live_views = 1"),
        ("drags_kept_by_view", "drags_kept_by_view = [\"vertical\"]"),
    ];
    for (key, rest) in rows {
        let error = generate("errors", &format!("{VIEW}{rest}\n")).unwrap_err();
        let Error::InvalidSpecValue {
            file, key: named, ..
        } = &error
        else {
            panic!("{rest}: {error}");
        };
        assert!(file.ends_with("spec.toml"), "{rest}: {error}");
        assert_eq!(named, key, "{rest}: {error}");
    }
    // A key the format does not have is quoted with its line.
    let error = generate("errors", &format!("{VIEW}colour = 1\n")).unwrap_err();
    assert!(matches!(error, Error::InvalidSpecSyntax { .. }));
    assert!(error.to_string().contains("colour = 1"), "{error}");
}

/// Each wanted text is in `text` after the one before, however either is broken into lines.
fn in_order(text: &str, wanted: &[String], what: &str) {
    let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = one_line(text);
    let mut rest = text.as_str();
    for want in wanted {
        let want = one_line(want);
        let Some(at) = rest.find(want.as_str()) else {
            panic!("{what}: no `{want}` after the ones before it in:\n{text}");
        };
        rest = &rest[at + want.len()..];
    }
}

/// Rust writes a kind's values by bit, Swift and Kotlin read them by the same bit, in the spec's order, each with its
/// type's reader; a record's fields likewise. One prop per type the format has.
#[test]
fn the_three_languages_agree_on_order_and_types() {
    // (type in the spec, what Swift reads it with, what Kotlin does)
    #[rustfmt::skip]
    let types = [
        ("bool", "{ bool = true }", "reader.bool()", "reader.bool()"),
        ("i32", "{ i32 = 1 }", "Int(reader.i32())", "reader.i32()"),
        ("f64", "{ f64 = 1.0 }", "reader.f64()", "reader.f64()"),
        ("text", "{ str = \"\" }", "reader.string()", "reader.string()"),
        ("tint", "{ color = \"#102030\" }", "reader.color()", "reader.color()"),
        ("edges", "{ insets = [1.0, 2.0, 3.0, 4.0] }", "reader.insets()", "reader.insets()"),
        ("size", "{ enum = \"Size\", default = \"large\" }",
            "(Size(rawValue: reader.u16()) ?? Size.small)", "Size.entries.getOrElse(reader.u16()) { Size.Small }"),
        ("row", "{ record = \"Row\" }", "Row(from: &reader)", "Row.readFrom(reader)"),
        ("icon", "{ record = \"InlayIcon\" }", "InlayIcon(from: &reader)", "InlayIcon.readFrom(reader)"),
        ("maybe", "{ option = \"f64\" }", "reader.option { $0.f64() }", "reader.option { reader.f64() }"),
        ("rows", "{ array = \"Row\" }", "reader.array { Row(from: &$0) }", "reader.array { Row.readFrom(reader) }"),
    ];
    let props = types.map(|(name, given, ..)| format!("{name} = {given}\n"));
    let spec = format!(
        "{VIEW}[props]\n{}\
         [events]\nopened = {{}}\npicked = {{ value = \"Row\" }}\n\
         [commands]\nclose = {{}}\npick = {{ value = \"Size\" }}\n\
         [enums]\nSize = [\"small\", \"large\"]\n\
         [records.Row]\ntitle = {{ str = \"\" }}\ncount = {{ i32 = 0 }}\n",
        props.concat()
    );
    let files = generate("order", &spec).unwrap();
    let text = |path: &str| {
        let file = files.iter().find(|file| file.path == Path::new(path));
        file.unwrap().text.clone()
    };
    let rust = text("src/generated.rs");
    let swift = text("apple/Generated.swift");
    let kotlin = text("android/kotlin/com/example/test/Generated.kt");

    let numbered = || types.iter().enumerate();
    in_order(
        &rust,
        &numbered()
            .map(|(bit, (name, ..))| {
                format!("if mask & 1 << {bit} != 0 {{ WireValue::write_to(&self.{name}, out);")
            })
            .collect::<Vec<_>>(),
        "Rust's write_props",
    );
    in_order(
        &swift,
        &numbered()
            .map(|(bit, (name, _, read, _))| {
                format!("if mask & (1 << {bit}) != 0 {{ props.{name} = {read} }}")
            })
            .collect::<Vec<_>>(),
        "Swift's applyProps",
    );
    in_order(
        &kotlin,
        &numbered()
            .map(|(bit, (name, _, _, read))| {
                format!("{name} = if (mask and (1L shl {bit}) != 0L) {read} else props.{name},")
            })
            .collect::<Vec<_>>(),
        "Kotlin's applyProps",
    );

    let owned = |lines: &[&str]| {
        lines
            .iter()
            .map(|line| (*line).to_owned())
            .collect::<Vec<_>>()
    };
    // (language, its text, what must follow what: a record's fields, an event's and a command's index)
    let rows = [
        (
            "Rust",
            &rust,
            owned(&[
                "WireValue::write_to(&self.title, out); WireValue::write_to(&self.count, out);",
                "title: WireValue::read_from(from)?, count: WireValue::read_from(from)?,",
                "0 => Some(ThingEvent::Opened)",
                "1 => Some(ThingEvent::Picked(",
                "ThingCommand::Pick(ref value) => { WireValue::write_to(value, out); 1 }",
            ]),
        ),
        (
            "Swift",
            &swift,
            owned(&[
                "self.title = reader.string() self.count = Int(reader.i32())",
                "writer.string(self.title) writer.i32(Int32(clamping: self.count))",
                "func sendOpenedEvent() { sendEvent(0)",
                "func sendPickedEvent(_ value: Row) { sendEvent(1) { value.write(to: &$0) }",
                "case 0: close()",
                "case 1: pick((Size(rawValue: reader.u16()) ?? Size.small))",
            ]),
        ),
        (
            "Kotlin",
            &kotlin,
            owned(&[
                "writer.string(this.title) writer.i32(this.count)",
                "reader.string(), reader.i32(),",
                "sendEvent(0)",
                "sendEvent(1) { writer -> value.writeTo(writer) }",
                "0 -> close()",
                "1 -> pick(Size.entries.getOrElse(reader.u16()) { Size.Small })",
            ]),
        ),
    ];
    for (language, text, wanted) in rows {
        in_order(text, &wanted, language);
    }
}
