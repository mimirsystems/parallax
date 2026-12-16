//! Languages: the app's language as one global that follows the OS and can change live, the widgets' own text per
//! language, and numbers, dates and units written the way a language writes them.
//!
//! The app's language is [`Language`], a GPUI global. It starts as the OS's preferred language
//! ([`Language::follow_system`]), the platform tells it when the OS changes ([`Language::set_system`]), and the app
//! can pin one ([`Language::choose`]); every change sets `rust-i18n`'s locale (so the app's own `t!` follows) and
//! redraws every window. The app's translations are `rust-i18n`'s own (`rust_i18n::i18n!("locales")` in the app's crate,
//! `t!`); [`rust_i18n`] is re-exported here for the version to match.
//!
//! Only the languages an app lists ship with it: one `language-xx` feature each (`language-de`, … or
//! `all-languages`), which carries the widgets' text ([`Text`]) and the number, date and unit data of the language.
//! English is built in. A language the app did not list shows in English.
//!
//! Right to left follows the language on every target: [`crate::LayoutDirection`] is the language's, and the navigators'
//! too, until the app or the platform (Android's own report) sets it.

mod format;
mod text;

use std::cell::RefCell;

use gpui::{App, Global};
pub use rust_i18n;
pub use text::Text;

use format::{Part, date, join, locale::Languages, locale::Locale, number};

/// The language the app shows in.
#[derive(Clone, Debug, Default)]
pub struct Language {
    /// The OS's preferred languages, most preferred first (BCP 47 tags).
    system: Vec<String>,
    /// The tag the app pinned, if it did.
    chosen: Option<String>,
    /// Counts the changes: 0 before the first, then one more each time (`generation`).
    generation: u32,
}

impl Global for Language {}

impl Language {
    /// The language global, started from the OS's preferred languages when the app has not set one. Call it once at
    /// startup (the facade's `run` does).
    pub fn follow_system(cx: &mut App) {
        if cx.has_global::<Language>() {
            return;
        }
        let system = sys_locale::get_locales().collect();
        Self::set_system(cx, system);
    }

    /// The OS's preferred languages changed: what the platform calls when the user changes them.
    pub fn set_system(cx: &mut App, system: Vec<String>) {
        if cx
            .try_global::<Language>()
            .is_some_and(|language| language.system == system)
        {
            return;
        }
        Self::update(cx, |language| language.system = system);
    }

    /// Pins the app's language to `tag` (`de`, `pt-BR`), or follows the OS again with `None`.
    pub fn choose(cx: &mut App, tag: Option<&str>) {
        Self::update(cx, |language| language.chosen = tag.map(str::to_owned));
    }

    /// The tag the app shows in: the pinned one, else the OS's most preferred, else `en`.
    pub fn tag(&self) -> &str {
        self.chosen
            .as_deref()
            .or(self.system.first().map(String::as_str))
            .unwrap_or("en")
    }

    /// A number that changes whenever the language may have: a cache keyed on the language keys on this, which is
    /// cheap to copy, instead of the tag.
    pub fn generation(&self) -> u32 {
        self.generation
    }

    fn update(cx: &mut App, change: impl FnOnce(&mut Language)) {
        let mut language = cx.try_global::<Language>().cloned().unwrap_or_default();
        change(&mut language);
        language.generation = language.generation.wrapping_add(1);
        rust_i18n::set_locale(language.tag());
        crate::LayoutDirection::follow_language(language.tag(), cx);
        cx.set_global(language);
        cx.refresh_windows();
    }
}

/// The language subtag of the app's locale (`de` of `de-AT`), lower case.
fn language() -> String {
    rust_i18n::locale()
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Whether the app shows in English: its language is English, or is one the app did not list (no data, no text).
pub fn is_english() -> bool {
    let language = language();
    language == "en" || !LANGUAGES.with(|languages| languages.borrow().supported(&language))
}

/// What the widgets say themselves ([`Text`]), in the app's language.
pub fn text(text: Text) -> &'static str {
    text.in_language(&language())
}

thread_local! {
    static LANGUAGES: RefCell<Languages> = RefCell::new(listed_languages());
}

/// English and the languages the app lists.
fn listed_languages() -> Languages {
    let mut data = serde_json::Map::new();
    for (tag, json) in format::LANGUAGE_DATA {
        match serde_json::from_str(json) {
            Ok(value) => {
                data.insert((*tag).to_owned(), value);
            }
            Err(error) => log::warn!("language data of `{tag}`: {error}"),
        }
    }
    let mut languages = Languages::default();
    languages.add(data);
    languages
}

/// The formats of the app's language: its tag, then English.
fn with_locale<R>(read: impl FnOnce(&Locale) -> R) -> R {
    let requested = [rust_i18n::locale().to_string()];
    let locale = LANGUAGES.with(|languages| languages.borrow_mut().resolve(&requested, "en-US"));
    read(&locale)
}

/// How wide a unit's or a name's text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    /// "kilometres", "Wednesday".
    Long,
    /// "km", "Wed".
    Short,
    /// The shortest the language writes.
    Narrow,
}

/// How much of a date is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateStyle {
    /// Numbers only: `12/2/2026`.
    Numeric,
    /// The month by name: `December 2, 2026`.
    Long,
    /// The weekday too: `Wednesday, December 2, 2026`.
    Full,
}

fn number_format(style: number::Style) -> number::Format {
    number::Format {
        style,
        ..number::Format::DEFAULT
    }
}

fn write_number(value: f64, format: &number::Format) -> String {
    with_locale(|locale| {
        let parts = number::format(&number::Value::from_f64(value), format, &locale.numbers);
        join(&parts)
    })
}

/// `value` as the language writes a number: `1,234.5` in English, `1.234,5` in German.
pub fn number(value: f64) -> String {
    write_number(value, &number_format(number::Style::Decimal))
}

/// `value` (1.0 is a whole) as a percentage: `50%`.
pub fn percent(value: f64) -> String {
    write_number(value, &number_format(number::Style::Percent))
}

/// `value` in the currency `code` (ISO 4217, `EUR`).
pub fn currency(value: f64, code: &str) -> String {
    let style = number::Style::Currency {
        code: code.to_owned(),
        display: number::CurrencyDisplay::Symbol,
    };
    write_number(value, &number_format(style))
}

/// `value` in `unit` (ECMA-402's sanctioned units: `kilometer`, `megabyte`, `celsius`), at `width`.
pub fn unit(value: f64, unit: &str, width: Width) -> String {
    let display = match width {
        Width::Long => number::UnitDisplay::Long,
        Width::Short => number::UnitDisplay::Short,
        Width::Narrow => number::UnitDisplay::Narrow,
    };
    let style = number::Style::Unit {
        unit: unit.to_owned(),
        display,
    };
    write_number(value, &number_format(style))
}

/// `day` written as the language writes dates, at `style`.
pub fn date(day: jiff::civil::Date, style: DateStyle) -> String {
    let mut format = date::Format {
        year: Some(date::Num::Numeric),
        day: Some(date::Num::Numeric),
        month: Some(match style {
            DateStyle::Numeric => date::Month::Num(date::Num::Numeric),
            DateStyle::Long | DateStyle::Full => date::Month::Text(date::Text::Long),
        }),
        ..date::Format::default()
    };
    if style == DateStyle::Full {
        format.weekday = Some(date::Text::Long);
    }
    // Midnight UTC of the day, written in UTC: the fields are the day's own.
    let ms = day
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .map_or(0.0, |zoned| zoned.timestamp().as_millisecond() as f64);
    with_locale(|locale| {
        let parts: Vec<Part> = date::format(ms, 0, date::Zone::Utc, None, None, &format, locale);
        join(&parts)
    })
}

/// The name of month `month` (1 is January) in the app's language.
pub fn month_name(month: i8, width: Width) -> String {
    let index = usize::try_from(month - 1).unwrap_or(0).min(11);
    with_locale(|locale| {
        let names = locale
            .dates
            .names
            .clone()
            .unwrap_or_else(|| format::locale::english_names().clone());
        match width {
            Width::Long => names.months[index].clone(),
            Width::Short | Width::Narrow => names.months_short[index].clone(),
        }
    })
}

/// The name of the weekday `weekday` (0 is Sunday) in the app's language.
pub fn weekday_name(weekday: i8, width: Width) -> String {
    let index = usize::try_from(weekday).unwrap_or(0).min(6);
    with_locale(|locale| {
        let names = locale
            .dates
            .names
            .clone()
            .unwrap_or_else(|| format::locale::english_names().clone());
        match width {
            Width::Long => names.weekdays[index].clone(),
            Width::Short | Width::Narrow => names.weekdays_short[index].clone(),
        }
    })
}
