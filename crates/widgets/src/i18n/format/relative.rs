// Ported from longbridge/nsh crates/nsh-js/src/web/format/relative.rs @ e7587d98. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE. Left out: the JavaScript binding and the tests (third_party/nsh/PORTED.md).
//! Relative time formatting (`Intl.RelativeTimeFormat`): "3 minutes ago"
//! and "in 2 days", from CLDR 49's relative time patterns for each
//! language. The number in a pattern is formatted by [`super::number`],
//! and the pattern is chosen by the plural category the language uses for
//! it ([`super::plural`]).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{
    Part,
    locale::Locale,
    number,
    plural::{self, Forms},
};

/// A unit of relative time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

impl Unit {
    /// The unit of `text`: its name, with or without the plural `s`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        Some(match text.strip_suffix('s').unwrap_or(text) {
            "second" => Unit::Second,
            "minute" => Unit::Minute,
            "hour" => Unit::Hour,
            "day" => Unit::Day,
            "week" => Unit::Week,
            "month" => Unit::Month,
            "quarter" => Unit::Quarter,
            "year" => Unit::Year,
            _ => return None,
        })
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Unit::Second => "second",
            Unit::Minute => "minute",
            Unit::Hour => "hour",
            Unit::Day => "day",
            Unit::Week => "week",
            Unit::Month => "month",
            Unit::Quarter => "quarter",
            Unit::Year => "year",
        }
    }
}

/// The length of a relative time (`style`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    Long,
    Short,
    Narrow,
}

impl Style {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Style::Long => "long",
            Style::Short => "short",
            Style::Narrow => "narrow",
        }
    }
}

/// Whether a number is written as a count or replaced by a named time
/// such as "yesterday" (`numeric`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Numeric {
    Always,
    Auto,
}

impl Numeric {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Numeric::Always => "always",
            Numeric::Auto => "auto",
        }
    }
}

/// A resolved relative time format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Format {
    pub(crate) style: Style,
    pub(crate) numeric: Numeric,
}

/// CLDR 49's `fields` relative time patterns, by style and unit.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Relative {
    pub(crate) long: Units,
    pub(crate) short: Units,
    pub(crate) narrow: Units,
}

impl Relative {
    fn units(&self, style: Style) -> &Units {
        match style {
            Style::Long => &self.long,
            Style::Short => &self.short,
            Style::Narrow => &self.narrow,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Units {
    pub(crate) second: UnitPatterns,
    pub(crate) minute: UnitPatterns,
    pub(crate) hour: UnitPatterns,
    pub(crate) day: UnitPatterns,
    pub(crate) week: UnitPatterns,
    pub(crate) month: UnitPatterns,
    pub(crate) quarter: UnitPatterns,
    pub(crate) year: UnitPatterns,
}

impl Units {
    fn get(&self, unit: Unit) -> &UnitPatterns {
        match unit {
            Unit::Second => &self.second,
            Unit::Minute => &self.minute,
            Unit::Hour => &self.hour,
            Unit::Day => &self.day,
            Unit::Week => &self.week,
            Unit::Month => &self.month,
            Unit::Quarter => &self.quarter,
            Unit::Year => &self.year,
        }
    }
}

/// One unit's patterns: past and future counts, and the named times
/// (`-1`: "yesterday") a language has.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct UnitPatterns {
    pub(crate) past: Forms,
    pub(crate) future: Forms,
    #[serde(default)]
    pub(crate) relative: BTreeMap<i32, String>,
}

/// The parts of `value` in `unit`: the named time when `numeric` is
/// `auto` and the language names it, else the count in its pattern.
pub(crate) fn format(value: f64, unit: Unit, format: &Format, locale: &Locale) -> Vec<Part> {
    let patterns = locale.relative.units(format.style).get(unit);
    if format.numeric == Numeric::Auto
        && value.fract() == 0.0
        && let Ok(offset) = i32::try_from(value as i64)
        && let Some(named) = patterns.relative.get(&offset)
    {
        return vec![Part {
            kind: "literal",
            value: named.clone(),
        }];
    }
    let forms = if value.is_sign_negative() {
        &patterns.past
    } else {
        &patterns.future
    };
    let number = number::Value::from_f64(value.abs());
    let number_format = number::Format {
        style: number::Style::Decimal,
        notation: number::Notation::Standard,
        sign: number::SignDisplay::Auto,
        grouping: number::Grouping::Auto,
        min_integer: 1,
        rounding: number::Rounding::Fraction { min: 0, max: 3 },
        strip_if_integer: false,
    };
    let (number_parts, operands) =
        number::format_with_operands(&number, &number_format, &locale.numbers);
    // Resolve the plural category from the rounded number as formatted
    // (ECMA-402 PartitionRelativeTimePattern -> ResolvePlural), so values like
    // `1.0001` or `0.9999` that round to `"1"` select the singular form.
    let operands = operands.unwrap_or_else(|| plural::Operands::of_f64(value));
    let pattern = forms.get(plural::category(locale.tag.as_str(), operands));
    let (before, after) = pattern.split_once("{0}").unwrap_or((pattern, ""));
    let mut parts = Vec::with_capacity(number_parts.len() + 2);
    if !before.is_empty() {
        parts.push(Part {
            kind: "literal",
            value: before.to_owned(),
        });
    }
    parts.extend(number_parts);
    if !after.is_empty() {
        parts.push(Part {
            kind: "literal",
            value: after.to_owned(),
        });
    }
    parts
}
