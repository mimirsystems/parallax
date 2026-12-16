// Ported from longbridge/nsh crates/nsh-js/src/web/format/locale.rs @ e7587d98. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE. Left out: the JavaScript binding and the tests (third_party/nsh/PORTED.md).
//! The language data: what a language (and its region) formats numbers
//! and dates with (the symbols, grouping and patterns CLDR gives them, as
//! browsers format), not CLDR itself: one JSON file per language in
//! `nsh-i18n`'s `data/`. English is built in (`nsh_i18n::ENGLISH`); the
//! others are the ones the app ships (nsh.json `locales`), which
//! [`Languages::add`] registers per VM. A language without data resolves
//! to the next requested one, then the device's, then `en-US`.
//!
//! A file holds a language's `numbers`, `dates`, `lists` (the patterns
//! `Intl.ListFormat` joins with) and `relative` time patterns, and
//! `regions`: by region (`"CH"`; `""` for a tag without one) the fields
//! of `numbers` and `dates` that differ there, each replacing the
//! language's. Every field is present but `plus`, `nan`, `exponential`,
//! `percentBefore`, `currencyGroup`, `currencyDecimal`, `currencyMark` and `digits` with `numberingSystem`, which a language
//! may leave out when they are what English writes: `+`, `NaN`, `E`, no
//! mark and Latin digits; and in `dates` the `calendar` (Gregorian),
//! `buddhistEra`, `short` and the names' `monthsNarrow` and `monthsAlone`,
//! which only some languages have.
//!
//! `units` holds a language's unit patterns by display, unit and plural
//! category, and `unitRegions` by region the ones that differ there;
//! both are generated from CLDR by `nsh-i18n`'s `units.py` ([`Units`]).
//! Data without `units` writes English's.
//!
//! `currencies` holds a language's currency symbols by ISO 4217 code,
//! and `currencyRegions` by region the ones that differ there; both are
//! generated from CLDR by `nsh-i18n`'s `currencies.py` ([`currencies`]).
//!
//! A file may also hold `numberingSystems`: by numbering system the
//! fields of `numbers` that differ when a tag asks for it
//! (`fa-u-nu-latn`, [`numbering_keyword`]), the way `regions` holds a
//! region's; a region may hold them too. A system is one CLDR has the
//! digits of and states none of its own: they are CLDR's, by its name.
//! [`Languages::resolve`] writes another system with the language's Latin
//! symbols, then CLDR root's for it ([`root`]), then the language's for
//! it, then its region's, as browsers do.
//!
//! A language that writes numbers with digits of its own says so in
//! `numbers`: `numberingSystem`, their name as `resolvedOptions()` reports
//! it, and `digits`, the ten of them. [`Numbers::write_digits`] applies
//! them in one pass where number parts leave `number::format`;
//! [`Numbers::in_digits`] writes a date's fields, whose names keep their
//! own digits. A language without them writes Latin digits and pays one
//! comparison.

use std::{collections::HashMap, rc::Rc, sync::OnceLock};

use serde::Deserialize;
use serde_json::Value;

use super::{Part, numbering, plural::Forms, relative::Relative, tag::Tag};

/// What a language (and its region) formats numbers with.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Numbers {
    pub(crate) decimal: String,
    pub(crate) group: String,
    /// Integer digits needed before the first separator is written, less
    /// three: 1 (`1,234`) or 2 (Spanish `1234`, `12.345`).
    pub(crate) min_grouping: u8,
    /// Groups of two after the first three (`12,34,567`, India).
    pub(crate) indian: bool,
    pub(crate) minus: String,
    /// Before a positive number a sign asks to show (`+`).
    #[serde(default = "plus")]
    pub(crate) plus: String,
    /// After the number (`12%`, `12 %`), or before it where
    /// `percentBefore` says so (Turkish `%12`).
    pub(crate) percent: String,
    /// The percent sign before the number, after its sign (`-%50`), where
    /// CLDR's percent pattern starts with it (`%#,##0`).
    #[serde(default)]
    pub(crate) percent_before: bool,
    /// `NaN`, in the language's words where it has them.
    #[serde(default = "not_a_number")]
    pub(crate) nan: String,
    /// Between a scientific mantissa and its exponent (`E`).
    #[serde(default = "exponential")]
    pub(crate) exponential: String,
    /// The currency before the number (`$1.00`) or after (`1,00 €`).
    pub(crate) currency_before: bool,
    /// Between the currency and the number.
    pub(crate) currency_space: String,
    /// The grouping separator of a currency amount, where CLDR gives one
    /// of its own (`currencyGroup`, Austria's `€ 1.234,50` beside its
    /// `1 234,5`); `group` where there is none.
    #[serde(default)]
    pub(crate) currency_group: Option<String>,
    /// The decimal separator of a currency amount, where CLDR gives one
    /// of its own (`currencyDecimal`, Swiss French `1'234.50 $US` beside
    /// its `1'234,5`); `decimal` where there is none.
    #[serde(default)]
    pub(crate) currency_decimal: Option<String>,
    /// Before a currency written first, where CLDR's currency pattern
    /// starts with a left-to-right mark (U+200E) keeping the currency on
    /// the number's side in right-to-left text (Persian's pattern starts
    /// with one). Written as a part of its own, as browsers do.
    #[serde(default)]
    pub(crate) currency_mark: String,
    /// Currency symbols by ISO 4217 code: the symbol and the narrow one
    /// (`("US$", "$")`), from the file's `currencies` with its region's
    /// `currencyRegions` entries over them ([`currencies`]). A code not
    /// here is written as itself.
    #[serde(skip)]
    pub(crate) currencies: HashMap<String, (String, String)>,
    /// Compact notation: the power of ten of each unit and its suffix.
    pub(crate) compact_short: Vec<(u8, String)>,
    /// `compactDisplay: "long"` (the short ones where there are none).
    pub(crate) compact_long: Vec<(u8, String)>,
    /// The digits numbers are written with: the language's own, which its
    /// `numbers` states with `digits` and `numberingSystem`, or the ones
    /// the tag asks for ([`numbering_keyword`]); [`read`] resolves them.
    #[serde(skip)]
    pub(crate) numbering: Numbering,
    /// Unit patterns (`style: "unit"`), from the file's `units` with its
    /// region's `unitRegions` entries over them ([`units`]).
    #[serde(skip)]
    pub(crate) units: Rc<Units>,
    /// The language and region whose plural rules pick a unit's pattern
    /// (`pt-PT`).
    #[serde(skip)]
    pub(crate) plural_tag: String,
}

/// CLDR's unit patterns by display and unit (`hour`, as
/// `Intl.NumberFormat`'s `unit` names it), each by plural category:
/// `{0}` is the number, the text around it the unit's, its spaces
/// literals. `nsh-i18n`'s `units.py` writes them from CLDR.
#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Units {
    pub(crate) long: HashMap<String, Forms>,
    pub(crate) short: HashMap<String, Forms>,
    pub(crate) narrow: HashMap<String, Forms>,
}

/// English's unit patterns: every unit `Intl.NumberFormat` knows, and
/// what a language without one of them writes.
pub(crate) fn english_units() -> &'static Units {
    static UNITS: OnceLock<Units> = OnceLock::new();
    UNITS.get_or_init(|| units(english(), "US").expect("English data"))
}

fn plus() -> String {
    "+".to_owned()
}

fn not_a_number() -> String {
    "NaN".to_owned()
}

fn exponential() -> String {
    "E".to_owned()
}

/// Latin digits, which every language writes with but those saying otherwise.
const LATIN: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];

/// The digits a language writes numbers with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Numbering {
    /// Their numbering system, as `resolvedOptions()` reports it (`latn`,
    /// Persian's `arabext`).
    pub(crate) system: String,
    /// The digits `0`…`9` are written with.
    pub(crate) digits: [char; 10],
}

impl Default for Numbering {
    fn default() -> Self {
        Self {
            system: "latn".to_owned(),
            digits: LATIN,
        }
    }
}

impl Numbering {
    /// `numbers`' `digits` and `numberingSystem`: a language states both
    /// (ten digits and their name, both strings) or neither.
    fn read(numbers: &Value) -> Result<Self, serde_json::Error> {
        use serde::de::Error as _;
        match (numbers.get("digits"), numbers.get("numberingSystem")) {
            (None, None) => Ok(Self::default()),
            (Some(Value::String(digits)), Some(Value::String(system)))
                if digits.chars().count() == 10 && !system.is_empty() =>
            {
                let digits: Vec<char> = digits.chars().collect();
                Ok(Self {
                    system: system.to_owned(),
                    digits: digits.try_into().expect("ten digits"),
                })
            }
            _ => Err(serde_json::Error::custom(
                "numbers: `digits` and `numberingSystem` come together, ten digits and their name",
            )),
        }
    }

    /// The numbering system a tag asks for ([`super::numbering`]).
    fn of((system, digits): numbering::System) -> Self {
        Self {
            system: system.to_owned(),
            digits,
        }
    }
}

impl Numbers {
    /// Whether the language writes digits of its own (not Latin's).
    fn own_digits(&self) -> bool {
        self.numbering.digits != LATIN
    }

    /// `text` with its digits in the numbering system.
    fn digits_of(&self, text: String) -> String {
        text.chars()
            .map(|c| match c.to_digit(10) {
                Some(d) => self.numbering.digits[d as usize],
                None => c,
            })
            .collect()
    }

    /// `text` with its digits in the numbering system: a date's field or a
    /// zone's offset. The names in a date are the language's as they are,
    /// a Korean month keeping the `1` of `1월` under `-u-nu-fullwide`, as
    /// browsers write them. A language with Latin digits is given back
    /// its text.
    pub(crate) fn in_digits(&self, text: String) -> String {
        if !self.own_digits() || !text.bytes().any(|b| b.is_ascii_digit()) {
            return text;
        }
        self.digits_of(text)
    }

    /// `parts` with every digit written in the numbering system: the pass
    /// a language with digits of its own pays, once, where number parts
    /// leave their formatter. One with Latin digits is given back as it is.
    pub(crate) fn write_digits(&self, parts: &mut [Part]) {
        if !self.own_digits() {
            return;
        }
        for part in parts {
            if part.value.bytes().any(|b| b.is_ascii_digit()) {
                part.value = self.digits_of(std::mem::take(&mut part.value));
            }
        }
    }
}

/// What a language formats dates and times with.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Dates {
    pub(crate) hour12: bool,
    /// 24-hour times pad the hour (`09:05`).
    pub(crate) pad_hour24: bool,
    pub(crate) am: String,
    pub(crate) pm: String,
    /// The day period before the time (`오후 3:04`).
    pub(crate) period_first: bool,
    /// Between the time and the day period after it.
    pub(crate) period_space: String,
    /// After an hour formatted alone in 24-hour time (`15 Uhr`, `15時`).
    pub(crate) hour_suffix: String,
    /// A numeric date: the fields in order and what follows each.
    pub(crate) numeric: Vec<(Field, String)>,
    /// `dateStyle: "short"` writes a two-digit year.
    #[serde(rename = "shortYear2digit")]
    pub(crate) short_year_2digit: bool,
    /// A date with a month name; `None`: written numerically.
    pub(crate) text: Option<Vec<(Field, String)>>,
    /// With `month: "long"`, where it differs (Spanish `16 de octubre de`).
    pub(crate) text_long: Option<Vec<(Field, String)>>,
    /// The weekday's place: before the date (and what follows it) or after.
    pub(crate) weekday_first: bool,
    pub(crate) weekday_sep: String,
    /// Between the date and the time.
    pub(crate) date_time_sep: String,
    /// `None`: English's ([`english_names`]).
    pub(crate) names: Option<Names>,
    /// The calendar dates are in where a tag asks for none: CLDR's
    /// `calendarPreference` for the language's territory (Thai's
    /// `buddhist`). Gregorian where the file leaves it out.
    #[serde(default)]
    pub(crate) calendar: Calendar,
    /// The Buddhist era's name (`พ.ศ.`), written before a year standing
    /// alone and in `dateStyle: "full"`. A language with one can be asked
    /// for the Buddhist calendar (`-u-ca-buddhist`); one without writes
    /// Gregorian dates.
    #[serde(default)]
    pub(crate) buddhist_era: String,
    /// `dateStyle: "short"`'s fields in order, where they differ from
    /// [`Self::numeric`]'s (Dari: `y/M/d` beside `M/d/y`).
    #[serde(default)]
    pub(crate) short: Option<Vec<(Field, String)>>,
    /// Chinese, Japanese and Korean: a date keeps its last field's unit
    /// (`16일`), and a month with a name is its number and the unit after
    /// it (`10月`) where the language has no month names. Korean's are
    /// that number and `월` (`1월`), a name that keeps its digits under
    /// another numbering system.
    pub(crate) cjk: bool,
}

/// A calendar dates can be written in: the Gregorian one, or the Buddhist
/// one (its year 543 more, CLDR's `buddhist`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Calendar {
    #[default]
    Gregory,
    Buddhist,
}

impl Calendar {
    /// The calendar a `-u-ca-` keyword or the `calendar` option names
    /// (any case), of those this formats; `None` for another.
    pub(crate) fn named(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case("gregory") {
            Some(Self::Gregory)
        } else if name.eq_ignore_ascii_case("buddhist") {
            Some(Self::Buddhist)
        } else {
            None
        }
    }

    /// Its name, as `resolvedOptions()` reports it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Gregory => "gregory",
            Self::Buddhist => "buddhist",
        }
    }

    /// The calendar a format writes in: `requested` (by the `calendar`
    /// option, else the tag's `-u-ca-`) where the language can write it,
    /// else the language's own. Buddhist dates need the era's name.
    pub(crate) fn resolve(requested: Option<Self>, dates: &Dates) -> Self {
        match requested {
            Some(Self::Gregory) => Self::Gregory,
            Some(Self::Buddhist) if !dates.buddhist_era.is_empty() => Self::Buddhist,
            _ => dates.calendar,
        }
    }
}

/// A field of a date pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Field {
    Year,
    Month,
    Day,
}

/// Month and weekday names (weekdays from Sunday).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Names {
    pub(crate) months: [String; 12],
    pub(crate) months_short: [String; 12],
    pub(crate) weekdays: [String; 7],
    pub(crate) weekdays_short: [String; 7],
    /// Narrow month names, where they are not the short name's first
    /// letter (Vietnamese and Chinese write the number: `10`).
    #[serde(default)]
    pub(crate) months_narrow: Option<[String; 12]>,
    /// Long month names standing alone, where they differ from a date's
    /// (Chinese `十月` beside `2026年10月16日`).
    #[serde(default)]
    pub(crate) months_alone: Option<[String; 12]>,
}

/// The patterns `Intl.ListFormat` joins a list with (CLDR's
/// `listPatterns`), by type and style.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Lists {
    pub(crate) conjunction: Patterns,
    pub(crate) disjunction: Patterns,
    pub(crate) unit: Patterns,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Patterns {
    pub(crate) long: Joint,
    pub(crate) short: Joint,
    pub(crate) narrow: Joint,
}

/// A list's patterns: the separator's place in the first pair, the pairs
/// between, the last pair, and a list of two. `{0}` and `{1}` are the
/// items, in order.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Joint {
    pub(crate) start: String,
    pub(crate) middle: String,
    pub(crate) end: String,
    pub(crate) pair: String,
}

/// A resolved locale: its tag and data (shared: formats keep a clone).
#[derive(Clone, Debug)]
pub(crate) struct Locale {
    /// As requested, without extensions (`de-AT`).
    pub(crate) tag: Tag,
    /// The tag `resolvedOptions()` reports: [`Self::tag`], ending with the
    /// numbering system it honored (`de-AT-u-nu-arab`).
    pub(crate) name: Rc<str>,
    /// The calendar the tag asks for (`-u-ca-gregory`), of those this
    /// formats ([`Calendar::named`]).
    pub(crate) calendar: Option<Calendar>,
    pub(crate) numbers: Rc<Numbers>,
    pub(crate) dates: Rc<Dates>,
    pub(crate) lists: Rc<Lists>,
    pub(crate) relative: Rc<Relative>,
}

/// English's data, built into the runtime.
fn english() -> &'static Value {
    static ENGLISH: OnceLock<Value> = OnceLock::new();
    ENGLISH.get_or_init(|| serde_json::from_str(super::ENGLISH).expect("English data"))
}

/// English's month and weekday names, which languages without names of
/// their own use.
pub(crate) fn english_names() -> &'static Names {
    static NAMES: OnceLock<Names> = OnceLock::new();
    NAMES.get_or_init(|| Names::deserialize(&english()["dates"]["names"]).expect("English data"))
}

/// A VM's language data: English and the languages the app registered.
#[derive(Default)]
pub(crate) struct Languages {
    /// By language (`de`), as the app's bundle carries it.
    data: HashMap<String, Value>,
    /// Resolved locales by tag, numbering system and calendar: `toLocaleString`
    /// resolves on every call.
    cache: HashMap<(Tag, Option<&'static str>, Option<Calendar>), Locale>,
}

impl Languages {
    /// Registers `languages` (by language subtag), replacing data a
    /// language had. Data that does not read (a field missing or of the
    /// wrong type, in the language or one of its regions) is left out with
    /// a warning.
    pub(crate) fn add(&mut self, languages: serde_json::Map<String, Value>) {
        for (lang, value) in languages {
            let lang = lang.to_ascii_lowercase();
            if lang == "en" {
                continue;
            }
            let regions = value
                .get("regions")
                .and_then(Value::as_object)
                .map(|r| r.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            // The language and each of its regions, with every numbering
            // system they state: what does not read is left out.
            let invalid = std::iter::once(String::new())
                .chain(regions)
                .find_map(|at| {
                    let region = value.get("regions").and_then(|r| r.get(at.as_str()));
                    let listed = [systems(Some(&value)), systems(region)]
                        .into_iter()
                        .collect::<Result<Vec<_>, _>>();
                    let listed = match listed {
                        Ok(listed) => listed.into_iter().flatten().collect::<Vec<_>>(),
                        Err(e) => return Some((at, e)),
                    };
                    let with_systems = listed
                        .iter()
                        .filter_map(|(system, _)| numbering::system(system))
                        .map(|system| read(&value, &lang, &at, Some(system)));
                    std::iter::once(read(&value, &lang, &at, None))
                        .chain(with_systems)
                        .find_map(Result::err)
                        .map(|e| (at, e))
                });
            match invalid {
                Some((region, e)) => {
                    let at = if region.is_empty() {
                        String::new()
                    } else {
                        format!(" (region {region})")
                    };
                    log::warn!("language data of `{lang}`{at}: {e}");
                }
                None => {
                    self.data.insert(lang, value);
                }
            }
        }
        self.cache.clear();
    }

    /// Whether `tag`'s language has data.
    pub(crate) fn supported(&self, tag: &str) -> bool {
        let lang = language(tag);
        lang == "en" || self.data.contains_key(&lang)
    }

    /// The first of `requested` with data, else `default` (the device's),
    /// else `en-US`. Tags are canonicalized (`en_us` → `en-US`) and lose
    /// their extensions but a numbering system ([`numbering_keyword`]),
    /// which the locale then writes and its name ends with
    /// (`fa-u-nu-latn`). One CLDR has no digits for (`roman`, or a
    /// misspelt name) is ignored, as browsers do.
    pub(crate) fn resolve(&mut self, requested: &[String], default: &str) -> Locale {
        let (tag, system, calendar) = requested
            .iter()
            .filter_map(|t| {
                Some((
                    Tag::parse(t)?,
                    numbering_keyword(t).and_then(numbering::system),
                    unicode_keyword(t, "ca").and_then(Calendar::named),
                ))
            })
            .find(|(t, _, _)| self.supported(t.as_str()))
            .or_else(|| {
                Tag::parse(default)
                    .filter(|t| self.supported(t.as_str()))
                    .map(|t| (t, None, None))
            })
            .unwrap_or_default();
        let key = (tag, system.map(|(name, _)| name), calendar);
        if let Some(locale) = self.cache.get(&key) {
            return locale.clone();
        }
        let (lang, region) = (language(tag.as_str()), region(tag.as_str()));
        let value = self.data.get(&lang).unwrap_or_else(|| english());
        // Registered data was read once when added; English is the
        // runtime's own.
        let (numbers, dates, lists, relative) = read(value, &lang, &region, system)
            .or_else(|_| read(english(), "en", &region, None))
            .expect("English data");
        let name: Rc<str> = match system {
            Some((name, _)) => format!("{}-u-nu-{name}", tag.as_str()).into(),
            None => tag.as_str().into(),
        };
        let locale = Locale {
            tag,
            name,
            calendar,
            numbers: Rc::new(numbers),
            dates: Rc::new(dates),
            lists: Rc::new(lists),
            relative: Rc::new(relative),
        };
        self.cache.insert(key, locale.clone());
        locale
    }
}

/// The numbering system a tag's Unicode extension asks for
/// (`fa-u-nu-latn`, `fa-U-NU-LATN`: `LATN`), as the tag writes it: the
/// one value of its `nu` keyword. `None` for a tag without the keyword,
/// for a value that is not three to eight letters and digits, and where the
/// keyword has several values, of which browsers honor none.
pub(crate) fn numbering_keyword(tag: &str) -> Option<&str> {
    unicode_keyword(tag, "nu")
}

/// The one value of the Unicode extension keyword `name` in `tag`
/// (`th-u-ca-gregory`, `ca`: `gregory`), as [`numbering_keyword`] reads
/// `nu`.
pub(crate) fn unicode_keyword<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    // Whether the tag is in its Unicode extension, and the keyword read there.
    let (mut in_unicode, mut key) = (false, "");
    let mut value = None;
    for subtag in tag.split('-') {
        match subtag.len() {
            // An extension's singleton; the private-use one ends the keywords.
            1 => {
                if subtag.eq_ignore_ascii_case("x") {
                    break;
                }
                in_unicode = subtag.eq_ignore_ascii_case("u");
                key = "";
            }
            2 => key = subtag,
            _ if in_unicode && key.eq_ignore_ascii_case(name) => {
                let a_value = (3..=8).contains(&subtag.len())
                    && subtag.bytes().all(|b| b.is_ascii_alphanumeric());
                if value.is_some() || !a_value {
                    return None;
                }
                value = Some(subtag);
            }
            _ => {}
        }
    }
    value
}

/// A language's or one of its regions' `numberingSystems`: each
/// numbering system CLDR has the digits of, as it writes its name, with
/// an object of the `numbers` fields that differ under it. Not `digits`
/// or `numberingSystem`: the digits of a numbering system are CLDR's,
/// by its name.
fn systems(data: Option<&Value>) -> Result<Vec<(&str, &Value)>, serde_json::Error> {
    use serde::de::Error as _;
    let Some(systems) = data.and_then(|d| d.get("numberingSystems")) else {
        return Ok(Vec::new());
    };
    let Value::Object(systems) = systems else {
        return Err(serde_json::Error::custom(
            "numberingSystems: an object by numbering system",
        ));
    };
    systems
        .iter()
        .map(|(system, fields)| {
            let known = numbering::system(system).is_some_and(|(name, _)| name == system);
            if !known || !fields.is_object() {
                return Err(serde_json::Error::custom(format!(
                    "numberingSystems: `{system}` is not a numbering system CLDR has the digits of, as it writes its name, with an object of the numbers fields"
                )));
            }
            if let Some(own) = ["digits", "numberingSystem"]
                .into_iter()
                .find(|field| fields.get(field).is_some())
            {
                return Err(serde_json::Error::custom(format!(
                    "numberingSystems: `{system}` states `{own}`: the digits of a numbering system are CLDR's, by its name"
                )));
            }
            Ok((system.as_str(), fields))
        })
        .collect()
}

/// `over`'s fields over `base`'s, where both are objects: each of
/// `over`'s replaces the field of the same name.
fn overlay(base: &mut Value, over: Option<&Value>) {
    if let (Some(base), Some(Value::Object(fields))) = (base.as_object_mut(), over) {
        for (field, value) in fields {
            base.insert(field.clone(), value.clone());
        }
    }
}

/// CLDR root's `numbers` for a numbering system a tag asks for and the
/// language has no fields of its own for: `arab` and `arabext`, the
/// only ones whose symbols differ from `latn`'s there, which every
/// language therefore formats with. `arab` writes the currency after the
/// number; `arabext` keeps the language's patterns, so its percent sign
/// takes the place of the language's, spacing included.
fn root((system, _): numbering::System, numbers: &Value) -> Option<Value> {
    Some(match system {
        "arab" => serde_json::json!({
            "decimal": "٫",
            "group": "٬",
            "minus": "\u{61c}-",
            "plus": "\u{61c}+",
            "percent": "٪\u{61c}",
            "exponential": "اس",
            "currencyBefore": false,
            "currencySpace": "\u{a0}",
            "currencyMark": "",
            "currencyGroup": null,
            "currencyDecimal": null,
            "percentBefore": false,
        }),
        "arabext" => serde_json::json!({
            "decimal": "٫",
            "group": "٬",
            "minus": "\u{200e}-\u{200e}",
            "plus": "\u{200e}+\u{200e}",
            "percent": numbers
                .get("percent")
                .and_then(Value::as_str)
                .map_or_else(|| "٪".to_owned(), |percent| percent.replace('%', "٪")),
            "exponential": "×۱۰^",
            "currencyGroup": null,
            "currencyDecimal": null,
        }),
        _ => return None,
    })
}

/// `data`'s numbers, dates, lists and relative time patterns in `region`:
/// the language's, with the region's fields over the numbers and dates.
/// With `system`, a numbering system the tag asks for other than the
/// language's own, numbers are written with its digits and symbols in the
/// order browsers resolve them: the language's Latin ones (a language whose
/// own digits are not Latin states them as `numberingSystems.latn`), CLDR
/// root's for the system, then the language's own for it, then its region's,
/// each under `numberingSystems`.
fn read(
    data: &Value,
    lang: &str,
    region: &str,
    system: Option<numbering::System>,
) -> Result<(Numbers, Dates, Lists, Relative), serde_json::Error> {
    let over = data.get("regions").and_then(|r| r.get(region));
    let merged = |key: &str| {
        let mut base = data.get(key).cloned().unwrap_or(Value::Null);
        overlay(&mut base, over.and_then(|o| o.get(key)));
        base
    };
    let mut numbers_value = merged("numbers");
    let mut numbering = Numbering::read(&numbers_value)?;
    if let Some(system) = system.filter(|(name, _)| numbering.system != *name) {
        let own = data.get("numberingSystems");
        overlay(&mut numbers_value, own.and_then(|s| s.get("latn")));
        let root = root(system, &numbers_value);
        overlay(&mut numbers_value, root.as_ref());
        overlay(&mut numbers_value, own.and_then(|s| s.get(system.0)));
        // A region's fields for the system come last, as Chinese as written
        // in Taiwan signs differently from `zh`.
        overlay(
            &mut numbers_value,
            over.and_then(|o| o.get("numberingSystems"))
                .and_then(|s| s.get(system.0)),
        );
        numbering = Numbering::of(system);
    }
    let mut numbers = Numbers::deserialize(numbers_value)?;
    numbers.numbering = numbering;
    numbers.currencies = currencies(data, region)?;
    if numbers.compact_long.is_empty() {
        numbers.compact_long = numbers.compact_short.clone();
    }
    numbers.units = Rc::new(units(data, region)?);
    numbers.plural_tag = if region.is_empty() {
        lang.to_owned()
    } else {
        format!("{lang}-{region}")
    };
    let dates = Dates::deserialize(merged("dates"))?;
    let lists = Lists::deserialize(data.get("lists").cloned().unwrap_or(Value::Null))?;
    let relative = Relative::deserialize(data.get("relative").cloned().unwrap_or(Value::Null))?;
    Ok((numbers, dates, lists, relative))
}

/// `data`'s unit patterns in `region`: its `units`, then the entries
/// `unitRegions` holds for the region, by display and unit. Data without
/// `units` takes English's.
fn units(data: &Value, region: &str) -> Result<Units, serde_json::Error> {
    let mut value = data
        .get("units")
        .unwrap_or_else(|| &english()["units"])
        .clone();
    if let Some(over) = data.get("unitRegions").and_then(|r| r.get(region)) {
        for display in ["long", "short", "narrow"] {
            if let Some(table) = value.get_mut(display) {
                overlay(table, over.get(display));
            }
        }
    }
    Units::deserialize(value)
}

/// `data`'s currency symbols in `region`: its `currencies`, then the
/// entries `currencyRegions` holds for the region. An entry is the symbol
/// (`"€"`) or, where the narrow one differs, both (`["US$", "$"]`);
/// `nsh-i18n`'s `currencies.py` writes them from CLDR.
fn currencies(
    data: &Value,
    region: &str,
) -> Result<HashMap<String, (String, String)>, serde_json::Error> {
    use serde::de::Error as _;
    let not_symbols = |code: &str| {
        serde_json::Error::custom(format!(
            "currencies: `{code}` is a symbol or [symbol, narrow symbol]"
        ))
    };
    let regional = data
        .get("currencyRegions")
        .and_then(|r| r.get(region))
        .and_then(Value::as_object);
    let mut out = HashMap::new();
    for table in [data.get("currencies").and_then(Value::as_object), regional]
        .into_iter()
        .flatten()
    {
        for (code, entry) in table {
            let symbols = match entry {
                Value::String(symbol) => (symbol.clone(), symbol.clone()),
                Value::Array(both) => match both.as_slice() {
                    [Value::String(symbol), Value::String(narrow)] => {
                        (symbol.clone(), narrow.clone())
                    }
                    _ => return Err(not_symbols(code)),
                },
                _ => return Err(not_symbols(code)),
            };
            out.insert(code.clone(), symbols);
        }
    }
    Ok(out)
}

fn language(tag: &str) -> String {
    tag.split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// The region of `tag` (`US`), or what the language implies (`zh-Hant`:
/// `TW`).
fn region(tag: &str) -> String {
    let mut region = String::new();
    let mut script = String::new();
    for part in tag.split(['-', '_']).skip(1) {
        match part.len() {
            4 if script.is_empty() => script = part.to_ascii_lowercase(),
            2 | 3 if region.is_empty() => region = part.to_ascii_uppercase(),
            _ => {}
        }
    }
    if region.is_empty() && script == "hant" {
        region.push_str("TW");
    }
    region
}
