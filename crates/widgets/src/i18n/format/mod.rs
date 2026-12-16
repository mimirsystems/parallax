//! Numbers, dates, lists, relative times and units in a language: the formatting core of Native Shell's `Intl`,
//! ported without its JavaScript binding (longbridge/nsh crates/nsh-js/src/web/format, see
//! third_party/nsh/PORTED.md).
//!
//! The language data is not CLDR: a language is one JSON file of a few kilobytes (`data/`). English is built in; the
//! others are the languages an app lists (the `language-xx` features).

// Ported whole: what the app's language API (`../../i18n.rs`) does not call yet (named zones, lists, relative times,
// the other date and number options) stays so Native Shell's fixes can be diffed in.
#![allow(dead_code)]
// The `expect`s are on English's data, built into the binary, and on digit runs of ten: impossible by construction.
#![allow(
    clippy::expect_used,
    reason = "built-in language data and ten-digit runs"
)]

pub(crate) mod date;
pub(crate) mod list;
pub(crate) mod locale;
pub(crate) mod number;
pub(crate) mod numbering;
pub(crate) mod plural;
pub(crate) mod relative;
pub(crate) mod tag;

/// English's data, built in.
pub(crate) const ENGLISH: &str = include_str!("../data/en.json");

/// One piece of a formatted text: what it is (`integer`, `decimal`, `literal`, …) and its text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    pub(crate) kind: &'static str,
    pub(crate) value: String,
}

/// The parts joined into the text.
pub(crate) fn join(parts: &[Part]) -> String {
    parts.iter().map(|p| p.value.as_str()).collect()
}

/// The data of each language an app lists: one row per `language-xx` feature, English left out.
pub(crate) const LANGUAGE_DATA: &[(&str, &str)] = &[
    #[cfg(feature = "language-de")]
    ("de", include_str!("../data/de.json")),
    #[cfg(feature = "language-es")]
    ("es", include_str!("../data/es.json")),
    #[cfg(feature = "language-fa")]
    ("fa", include_str!("../data/fa.json")),
    #[cfg(feature = "language-fr")]
    ("fr", include_str!("../data/fr.json")),
    #[cfg(feature = "language-hi")]
    ("hi", include_str!("../data/hi.json")),
    #[cfg(feature = "language-id")]
    ("id", include_str!("../data/id.json")),
    #[cfg(feature = "language-it")]
    ("it", include_str!("../data/it.json")),
    #[cfg(feature = "language-ja")]
    ("ja", include_str!("../data/ja.json")),
    #[cfg(feature = "language-ko")]
    ("ko", include_str!("../data/ko.json")),
    #[cfg(feature = "language-nl")]
    ("nl", include_str!("../data/nl.json")),
    #[cfg(feature = "language-pl")]
    ("pl", include_str!("../data/pl.json")),
    #[cfg(feature = "language-pt")]
    ("pt", include_str!("../data/pt.json")),
    #[cfg(feature = "language-ru")]
    ("ru", include_str!("../data/ru.json")),
    #[cfg(feature = "language-sv")]
    ("sv", include_str!("../data/sv.json")),
    #[cfg(feature = "language-th")]
    ("th", include_str!("../data/th.json")),
    #[cfg(feature = "language-tr")]
    ("tr", include_str!("../data/tr.json")),
    #[cfg(feature = "language-vi")]
    ("vi", include_str!("../data/vi.json")),
    #[cfg(feature = "language-zh")]
    ("zh", include_str!("../data/zh.json")),
];
