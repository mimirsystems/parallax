// Ported from longbridge/nsh crates/nsh-js/src/web/format/number.rs @ e7587d98. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE. Left out: the JavaScript binding and the tests (third_party/nsh/PORTED.md).
//! Number formatting (`Intl.NumberFormat`, `Number.prototype.
//! toLocaleString`): decimal digits rounded half away from zero (from the
//! shortest representation of a double, as ICU does: `1.005` rounds to
//! `1.01`), grouped and signed by the locale, with percent, currency, unit,
//! compact and scientific forms. The output is a list of parts
//! (`formatToParts`); `format` joins them. The digits are the
//! numbering system's: the language's own, or the one the tag asks for
//! (`fa-u-nu-latn`). A language whose are not Latin has them written once,
//! where the parts leave [`format`] (`Numbers::write_digits`), so every
//! caller gets them.

use super::{
    Part,
    locale::{Numbers, Units, english_units},
    plural::{self, Category, Operands},
};

/// What is formatted besides the number.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Style {
    Decimal,
    Percent,
    Currency {
        code: String,
        display: CurrencyDisplay,
    },
    Unit {
        unit: String,
        display: UnitDisplay,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CurrencyDisplay {
    Symbol,
    NarrowSymbol,
    Code,
    Name,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UnitDisplay {
    Short,
    Narrow,
    Long,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Notation {
    Standard,
    Scientific,
    Engineering,
    Compact { long: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SignDisplay {
    Auto,
    Never,
    Always,
    ExceptZero,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grouping {
    Always,
    /// The locale's (`true`).
    Auto,
    Min2,
    Off,
}

/// How digits are rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rounding {
    Fraction {
        min: u8,
        max: u8,
    },
    Significant {
        min: u8,
        max: u8,
    },
    /// Both, keeping the more precise (`morePrecision`, compact's default)
    /// or the less precise result.
    Both {
        min_fraction: u8,
        max_fraction: u8,
        min_significant: u8,
        max_significant: u8,
        more: bool,
    },
}

/// Resolved options.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Format {
    pub(crate) style: Style,
    pub(crate) notation: Notation,
    pub(crate) sign: SignDisplay,
    pub(crate) grouping: Grouping,
    pub(crate) min_integer: u8,
    pub(crate) rounding: Rounding,
    /// `trailingZeroDisplay: "stripIfInteger"`.
    pub(crate) strip_if_integer: bool,
}

impl Format {
    /// `toLocaleString()`'s: up to three fraction digits, grouped.
    pub(crate) const DEFAULT: Format = Format {
        style: Style::Decimal,
        notation: Notation::Standard,
        sign: SignDisplay::Auto,
        grouping: Grouping::Auto,
        min_integer: 1,
        rounding: Rounding::Fraction { min: 0, max: 3 },
        strip_if_integer: false,
    };
}

/// The fraction digits of a currency (ISO 4217): two unless listed, as
/// CLDR 49 has them, which is what browsers format with (`IQD` has none
/// where ISO 4217 gives three). Codes ISO 4217 has withdrawn are left out.
pub(crate) fn currency_digits(code: &str) -> u8 {
    match code {
        "JPY" | "KRW" | "VND" | "CLP" | "ISK" | "UGX" | "PYG" | "XAF" | "XOF" | "RWF" | "KMF"
        | "GNF" | "DJF" | "VUV" | "AFN" | "ALL" | "BIF" | "COP" | "HUF" | "IDR" | "IQD" | "IRR"
        | "KPW" | "LAK" | "LBP" | "MGA" | "MMK" | "SOS" | "SYP" | "UYI" | "XPF" | "YER" => 0,
        "BHD" | "KWD" | "OMR" | "JOD" | "LYD" | "TND" => 3,
        "CLF" | "UYW" => 4,
        _ => 2,
    }
}

/// A number to format.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Nan,
    Infinite { negative: bool },
    Finite(Decimal),
}

/// A finite decimal: `0.d₁d₂… × 10^point`, without leading or trailing
/// zeros (zero has no digits).
#[derive(Clone, Debug, PartialEq, Default)]
pub(crate) struct Decimal {
    pub(crate) negative: bool,
    pub(crate) digits: Vec<u8>,
    pub(crate) point: i32,
}

impl Value {
    /// A double, by its shortest representation.
    pub(crate) fn from_f64(x: f64) -> Value {
        if x.is_nan() {
            return Value::Nan;
        }
        if x.is_infinite() {
            return Value::Infinite { negative: x < 0.0 };
        }
        let negative = x.is_sign_negative();
        // `{:e}` writes the shortest digits that round-trip: `1.005e0`.
        let text = format!("{:e}", x.abs());
        let (mantissa, exponent) = text.split_once('e').unwrap_or((&text, "0"));
        let exponent: i32 = exponent.parse().unwrap_or(0);
        let digits: Vec<u8> = mantissa.bytes().filter(u8::is_ascii_digit).collect();
        let mut d = Decimal {
            negative,
            digits,
            point: exponent + 1,
        };
        d.normalize();
        Value::Finite(d)
    }

    /// A decimal string (`"-1234.5"`, `"1e21"`, a BigInt's digits); `None`
    /// when it is not one.
    pub(crate) fn parse(text: &str) -> Option<Value> {
        let text = text.trim();
        let (negative, rest) = match text.as_bytes().first() {
            Some(b'-') => (true, &text[1..]),
            Some(b'+') => (false, &text[1..]),
            _ => (false, text),
        };
        match rest {
            "Infinity" => return Some(Value::Infinite { negative }),
            "NaN" => return Some(Value::Nan),
            _ => {}
        }
        let (mantissa, exponent) = match rest.find(['e', 'E']) {
            Some(i) => (&rest[..i], rest[i + 1..].parse::<i32>().ok()?),
            None => (rest, 0),
        };
        // An unbounded exponent overflows `point` below and, in `split`, allocates unbounded zeroes.
        if !(-4096..=4096).contains(&exponent) {
            return None;
        }
        let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        if (int.is_empty() && frac.is_empty())
            || !int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let mut d = Decimal {
            negative,
            digits: int.bytes().chain(frac.bytes()).collect(),
            point: int.len() as i32 + exponent,
        };
        d.normalize();
        Some(Value::Finite(d))
    }
}

impl Decimal {
    fn normalize(&mut self) {
        let lead = self.digits.iter().take_while(|&&d| d == b'0').count();
        self.digits.drain(..lead);
        self.point -= lead as i32;
        while self.digits.last() == Some(&b'0') {
            self.digits.pop();
        }
        if self.digits.is_empty() {
            self.point = 0;
        }
    }

    fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// The power of ten of the first digit (`1234`: 3).
    fn magnitude(&self) -> i32 {
        self.point - 1
    }

    /// Keeps the first `keep` digits, rounding half away from zero.
    fn round(&mut self, keep: i32) {
        if keep < 0 {
            self.digits.clear();
            self.point = 0;
            return;
        }
        let k = keep as usize;
        if k >= self.digits.len() {
            return;
        }
        let up = self.digits[k] >= b'5';
        self.digits.truncate(k);
        if up {
            let mut i = k;
            loop {
                if i == 0 {
                    self.digits.insert(0, b'1');
                    self.point += 1;
                    break;
                }
                i -= 1;
                if self.digits[i] == b'9' {
                    self.digits[i] = b'0';
                } else {
                    self.digits[i] += 1;
                    break;
                }
            }
        }
        self.normalize();
    }

    /// Rounded with `rounding`; the minimum fraction digits to show.
    fn rounded(&self, rounding: Rounding) -> (Decimal, usize) {
        let fraction = |min: u8, max: u8| {
            let mut d = self.clone();
            d.round(d.point + i32::from(max));
            (d, usize::from(min), -i32::from(max))
        };
        let significant = |min: u8, max: u8| {
            let mut d = self.clone();
            d.round(i32::from(max));
            // ECMA-402 ToRawPrecision: zero uses exponent 0 (`point = 1`), and
            // non-zero values use the post-rounding exponent (carry-over across
            // a power of ten increments `d.point`).
            let point = if d.is_zero() { 1 } else { d.point };
            let magnitude = point - i32::from(max);
            let shown = i32::from(min) - point;
            (d, shown.max(0) as usize, magnitude)
        };
        let (d, min, _) = match rounding {
            Rounding::Fraction { min, max } => fraction(min, max),
            Rounding::Significant { min, max } => significant(min, max),
            Rounding::Both {
                min_fraction,
                max_fraction,
                min_significant,
                max_significant,
                more,
            } => {
                let f = fraction(min_fraction, max_fraction);
                let s = significant(min_significant, max_significant);
                // The smaller rounding magnitude is the more precise one.
                if (s.2 <= f.2) == more { s } else { f }
            }
        };
        (d, min)
    }

    /// The plural operands of the number as written with at least
    /// `min_fraction` fraction digits (none when `strip_if_integer` and
    /// they are all zero).
    fn operands(&self, min_fraction: usize, strip_if_integer: bool) -> Operands {
        let (int, frac) = self.split(1, min_fraction);
        let zero_fraction = frac.bytes().all(|b| b == b'0');
        Operands {
            // Past u64 the operand saturates — but to the last 19 digits, not MAX:
            // the % 10 / % 100 rules read those, and MAX misclassifies them all.
            i: int.parse().unwrap_or_else(|_| {
                int[int.len().saturating_sub(19)..]
                    .parse()
                    .unwrap_or(u64::MAX)
            }),
            v: if strip_if_integer && zero_fraction {
                0
            } else {
                frac.len()
            },
            zero_fraction,
        }
    }

    /// The integer and fraction digits, with at least `min_fraction`
    /// fraction digits and `min_integer` integer ones.
    fn split(&self, min_integer: u8, min_fraction: usize) -> (String, String) {
        let mut int = String::new();
        let mut frac = String::new();
        for (i, &d) in self.digits.iter().enumerate() {
            if (i as i32) < self.point {
                int.push(char::from(d));
            } else {
                frac.push(char::from(d));
            }
        }
        for _ in self.digits.len() as i32..self.point {
            int.push('0');
        }
        if self.point < 0 {
            frac.insert_str(0, &"0".repeat((-self.point) as usize));
        }
        while frac.len() < min_fraction {
            frac.push('0');
        }
        while int.len() < usize::from(min_integer.max(1)) {
            int.insert(0, '0');
        }
        (int, frac)
    }
}

fn push(parts: &mut Vec<Part>, kind: &'static str, value: impl Into<String>) {
    let value = value.into();
    if !value.is_empty() {
        parts.push(Part { kind, value });
    }
}

/// Whether `c` is a bidi mark CLDR puts at a sign's ends (`\u{200e}−`,
/// `\u{61c}+`), keeping the sign on the number's side in right-to-left
/// text.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{61c}')
}

/// `text` as parts: the spaces and bidi marks at its ends literals, the
/// rest `kind`. Browsers write the mark before a sign the way they
/// write the one before a currency, as a literal of its own.
fn push_spaced(parts: &mut Vec<Part>, kind: &'static str, text: &str) {
    let core = text.trim_matches(|c: char| c.is_whitespace() || is_mark(c));
    let start = text.find(core).unwrap_or(0);
    push(parts, "literal", &text[..start]);
    push(parts, kind, core);
    push(parts, "literal", &text[start + core.len()..]);
}

/// Groups `int` into `parts`.
fn group(parts: &mut Vec<Part>, int: &str, numbers: &Numbers, grouping: Grouping) {
    let min = match grouping {
        Grouping::Off => {
            push(parts, "integer", int);
            return;
        }
        Grouping::Always => 1,
        Grouping::Min2 => 2,
        Grouping::Auto => numbers.min_grouping,
    };
    if int.len() < 3 + usize::from(min) {
        push(parts, "integer", int);
        return;
    }
    // Group sizes from the right: 3, then 3 (or 2 in India).
    let mut cuts = Vec::new();
    let mut end = int.len();
    let mut size = 3;
    while end > size {
        end -= size;
        cuts.push(end);
        if numbers.indian {
            size = 2;
        }
    }
    let mut start = 0;
    for &cut in cuts.iter().rev() {
        push(parts, "integer", &int[start..cut]);
        push(parts, "group", numbers.group.as_str());
        start = cut;
    }
    push(parts, "integer", &int[start..]);
}

/// A currency's symbol in a locale: its language's or region's from
/// CLDR ([`Numbers::currencies`]), the code where it has none.
fn currency_symbol(code: &str, display: CurrencyDisplay, numbers: &Numbers) -> String {
    match (display, numbers.currencies.get(code)) {
        (CurrencyDisplay::Symbol, Some((symbol, _))) => symbol.clone(),
        (CurrencyDisplay::NarrowSymbol, Some((_, narrow))) => narrow.clone(),
        _ => code.to_owned(),
    }
}

/// Whether CLDR's currency spacing puts a no-break space between `c`, the
/// symbol's character next to the number, and a digit where the pattern
/// has none (`currencySpacing`'s `[[:^S:]&[:^Z:]]`): after letters
/// (`Rp\u{a0}1.235`, `USD\u{a0}1.00`) and a dot (`Fr.\u{a0}1.00`), not
/// after a currency sign (`US$1.00`, `€1.00`).
fn spaced_from_digits(c: char) -> bool {
    let sign = matches!(
        c,
        '$' | '\u{a2}'..='\u{a5}'
            | '\u{58f}'
            | '\u{60b}'
            | '\u{9f2}'..='\u{9f3}'
            | '\u{e3f}'
            | '\u{17db}'
            | '\u{20a0}'..='\u{20c0}'
            | '\u{fdfc}'
            | '\u{ffe0}'..='\u{ffe1}'
            | '\u{ffe5}'..='\u{ffe6}'
    );
    !sign && !c.is_whitespace()
}

/// Whether `unit` is one this formatter knows (else a `RangeError`).
pub(crate) fn known_unit(unit: &str) -> bool {
    english_units().long.contains_key(unit)
}

/// `unit`'s pattern for `display` in the language of `numbers`, by the
/// plural category of the number as written; English's where the
/// language has none.
fn unit_pattern<'a>(
    numbers: &'a Numbers,
    unit: &str,
    display: UnitDisplay,
    operands: Option<Operands>,
) -> &'a str {
    let table = |units: &'a Units| match display {
        UnitDisplay::Long => &units.long,
        UnitDisplay::Short => &units.short,
        UnitDisplay::Narrow => &units.narrow,
    };
    let Some(forms) = table(&numbers.units)
        .get(unit)
        .or_else(|| table(english_units()).get(unit))
    else {
        return "{0}";
    };
    let category = operands.map_or(Category::Other, |n| {
        plural::category(&numbers.plural_tag, n)
    });
    forms.get(category)
}

/// A unit pattern's text before or after the number: its spaces as
/// literals, the rest as the unit (`"{0} km/h"`, `"攝氏 {0} 度"`).
fn push_unit(parts: &mut Vec<Part>, text: &str) {
    let core = text.trim_matches(char::is_whitespace);
    if core.is_empty() {
        push(parts, "literal", text);
        return;
    }
    let start = text.len() - text.trim_start_matches(char::is_whitespace).len();
    push(parts, "literal", &text[..start]);
    push(parts, "unit", core);
    push(parts, "literal", &text[start + core.len()..]);
}

/// The parts of `value`, their digits the language's.
pub(crate) fn format(value: &Value, f: &Format, numbers: &Numbers) -> Vec<Part> {
    format_with_operands(value, f, numbers).0
}

/// The parts of `value` and, for finite numbers, the plural operands of the
/// rounded digits as written.
pub(crate) fn format_with_operands(
    value: &Value,
    f: &Format,
    numbers: &Numbers,
) -> (Vec<Part>, Option<Operands>) {
    let mut parts = Vec::new();
    let (negative, number) = match value {
        Value::Nan => (false, None),
        Value::Infinite { negative } => (*negative, None),
        Value::Finite(d) => (d.negative, Some(d.clone())),
    };
    let mut body = Vec::new();
    let mut zero = false;
    let mut operands = None;
    match number {
        None if matches!(value, Value::Nan) => {
            // NaN counts as zero for `exceptZero`: it has no sign to show.
            zero = true;
            push(&mut body, "nan", numbers.nan.as_str());
        }
        None => push(&mut body, "infinity", "∞"),
        Some(mut d) => {
            if f.style == Style::Percent && !d.is_zero() {
                d.point += 2;
            }
            zero = number_body(&mut body, d, f, numbers, &mut operands);
        }
    }
    let sign = match (f.sign, negative, zero) {
        (SignDisplay::Never, ..) => None,
        (SignDisplay::Auto, true, _) => Some(true),
        (SignDisplay::Always, n, _) => Some(n),
        (SignDisplay::ExceptZero, n, false) => Some(n),
        (SignDisplay::Negative, true, false) => Some(true),
        _ => None,
    };
    let sign = |parts: &mut Vec<Part>| match sign {
        Some(true) => push_spaced(parts, "minusSign", &numbers.minus),
        Some(false) => push_spaced(parts, "plusSign", &numbers.plus),
        None => {}
    };
    match &f.style {
        Style::Decimal => {
            sign(&mut parts);
            parts.append(&mut body);
        }
        Style::Percent => {
            sign(&mut parts);
            if numbers.percent_before {
                push_spaced(&mut parts, "percentSign", &numbers.percent);
                parts.append(&mut body);
            } else {
                parts.append(&mut body);
                push_spaced(&mut parts, "percentSign", &numbers.percent);
            }
        }
        Style::Currency { code, display } => {
            for (kind, separator) in [
                ("group", &numbers.currency_group),
                ("decimal", &numbers.currency_decimal),
            ] {
                if let Some(separator) = separator {
                    for part in body.iter_mut().filter(|p| p.kind == kind) {
                        part.value.clone_from(separator);
                    }
                }
            }
            let symbol = currency_symbol(code, *display, numbers);
            let spaced = symbol.chars().last().is_some_and(spaced_from_digits);
            sign(&mut parts);
            if numbers.currency_before && *display != CurrencyDisplay::Name {
                push(&mut parts, "literal", numbers.currency_mark.as_str());
                push(&mut parts, "currency", symbol);
                let space = if numbers.currency_space.is_empty() && spaced {
                    "\u{a0}"
                } else {
                    numbers.currency_space.as_str()
                };
                push(&mut parts, "literal", space);
                parts.append(&mut body);
            } else {
                parts.append(&mut body);
                let space = if numbers.currency_space.is_empty() {
                    "\u{a0}"
                } else {
                    numbers.currency_space.as_str()
                };
                push(&mut parts, "literal", space);
                push(&mut parts, "currency", symbol);
            }
        }
        Style::Unit { unit, display } => {
            if unit == "percent" && *display != UnitDisplay::Long {
                // A short or narrow percent is written as a percent is, with
                // the language's percent sign and spacing (`5\u{a0}%`,
                // Turkish `-%5`), the sign as a `unit` part.
                sign(&mut parts);
                if numbers.percent_before {
                    push_unit(&mut parts, &numbers.percent);
                    parts.append(&mut body);
                } else {
                    parts.append(&mut body);
                    push_unit(&mut parts, &numbers.percent);
                }
            } else {
                // Other units keep the pattern's text first (`攝氏 -5 度`,
                // `yüzde -5`).
                let pattern = unit_pattern(numbers, unit, *display, operands);
                let (before, after) = pattern.split_once("{0}").unwrap_or(("", pattern));
                push_unit(&mut parts, before);
                sign(&mut parts);
                parts.append(&mut body);
                push_unit(&mut parts, after);
            }
        }
    }
    numbers.write_digits(&mut parts);
    (parts, operands)
}

/// The digits (and exponent or compact suffix) of a finite number into
/// `parts`; whether it rounded to zero. `operands`: the number as
/// written, for its plural category.
fn number_body(
    parts: &mut Vec<Part>,
    d: Decimal,
    f: &Format,
    numbers: &Numbers,
    operands: &mut Option<Operands>,
) -> bool {
    match f.notation {
        Notation::Standard => {
            let (d, min_fraction) = d.rounded(f.rounding);
            digits(parts, &d, min_fraction, f, numbers, f.grouping);
            *operands = Some(d.operands(min_fraction, f.strip_if_integer));
            d.is_zero()
        }
        Notation::Scientific | Notation::Engineering => {
            let step = if f.notation == Notation::Engineering {
                3
            } else {
                1
            };
            let exponent_of = |d: &Decimal| {
                if d.is_zero() {
                    0
                } else {
                    d.magnitude().div_euclid(step) * step
                }
            };
            let mut exponent = exponent_of(&d);
            let mut scaled = Decimal {
                point: d.point - exponent,
                ..d.clone()
            };
            let (mut rounded, mut min_fraction) = scaled.rounded(f.rounding);
            // Rounding up may reach the next power (9.9995 → 10).
            let after = exponent_of(&Decimal {
                point: rounded.point + exponent,
                ..rounded.clone()
            });
            if after != exponent {
                exponent = after;
                scaled.point = d.point - exponent;
                (rounded, min_fraction) = scaled.rounded(f.rounding);
            }
            digits(parts, &rounded, min_fraction, f, numbers, Grouping::Off);
            // Plural rules read the number the notation writes (`2,1E1
            // час`: 21).
            *operands = Some(
                Decimal {
                    point: rounded.point + exponent,
                    ..rounded.clone()
                }
                .operands(0, true),
            );
            push(parts, "exponentSeparator", numbers.exponential.as_str());
            if exponent < 0 {
                push_spaced(parts, "exponentMinusSign", &numbers.minus);
            }
            push(parts, "exponentInteger", exponent.abs().to_string());
            rounded.is_zero()
        }
        Notation::Compact { long } => {
            let units = if long {
                &numbers.compact_long
            } else {
                &numbers.compact_short
            };
            let unit_of = |magnitude: i32| {
                units
                    .iter()
                    .rev()
                    .find(|(power, _)| i32::from(*power) <= magnitude)
                    .map(|(power, suffix)| (*power, suffix.as_str()))
            };
            let mut unit = if d.is_zero() {
                None
            } else {
                unit_of(d.magnitude())
            };
            let scale = |unit: Option<(u8, &str)>| {
                let mut scaled = d.clone();
                if !scaled.is_zero() {
                    scaled.point -= unit.map_or(0, |(p, _)| i32::from(p));
                }
                scaled.rounded(f.rounding)
            };
            let (mut rounded, mut min_fraction) = scale(unit);
            // `999,999` rounds to `1000K`: written `1M`.
            if !rounded.is_zero() {
                let magnitude = rounded.magnitude() + unit.map_or(0, |(p, _)| i32::from(p));
                let next = unit_of(magnitude);
                if next != unit {
                    unit = next;
                    (rounded, min_fraction) = scale(unit);
                }
            }
            let grouping = if f.grouping == Grouping::Auto {
                Grouping::Min2
            } else {
                f.grouping
            };
            digits(parts, &rounded, min_fraction, f, numbers, grouping);
            // `2 тысячи часов`: plural rules read 2000.
            let power = unit.map_or(0, |(p, _)| i32::from(p));
            *operands = Some(if power == 0 {
                rounded.operands(min_fraction, f.strip_if_integer)
            } else {
                Decimal {
                    point: rounded.point + power,
                    ..rounded.clone()
                }
                .operands(0, true)
            });
            if let Some((_, suffix)) = unit {
                push_spaced(parts, "compact", suffix);
            }
            rounded.is_zero()
        }
    }
}

fn digits(
    parts: &mut Vec<Part>,
    d: &Decimal,
    min_fraction: usize,
    f: &Format,
    numbers: &Numbers,
    grouping: Grouping,
) {
    let (int, mut frac) = d.split(f.min_integer, min_fraction);
    if f.strip_if_integer && frac.bytes().all(|b| b == b'0') {
        frac.clear();
    }
    group(parts, &int, numbers, grouping);
    if !frac.is_empty() {
        push(parts, "decimal", numbers.decimal.as_str());
        push(parts, "fraction", frac);
    }
}
