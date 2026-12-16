// Ported from longbridge/nsh crates/nsh-js/src/web/format/date.rs @ e7587d98. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE. Left out: the JavaScript binding and the tests (third_party/nsh/PORTED.md).
//! Date and time formatting (`Intl.DateTimeFormat`, `Date.prototype.
//! toLocale{,Date,Time}String`): the Gregorian calendar, or the Buddhist
//! one where the language prefers it or a tag asks for it (its years 543
//! more, the months and days the same), the fields asked for in the
//! locale's order, 12- or 24-hour times. Times are local (the
//! offset QuickJS's `Date` uses), UTC, or a fixed offset: there is no time
//! zone database.

use super::{
    Part,
    locale::{Calendar, Dates, Field, Locale, Numbers, english_names},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Text {
    Long,
    Short,
    Narrow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Num {
    Numeric,
    TwoDigit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Month {
    Num(Num),
    Text(Text),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HourCycle {
    H11,
    H12,
    H23,
    H24,
}

impl HourCycle {
    pub(crate) fn name(self) -> &'static str {
        match self {
            HourCycle::H11 => "h11",
            HourCycle::H12 => "h12",
            HourCycle::H23 => "h23",
            HourCycle::H24 => "h24",
        }
    }
}

/// The time zone times are written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Zone {
    Local,
    Utc,
    /// Minutes east of UTC.
    Offset(i32),
    /// A zone the app ships (nsh.json `timeZones`), by its index in the
    /// VM's `Zones`.
    Named(u16),
}

/// How `timeZoneName` writes a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZoneName {
    Short,
    Long,
    ShortOffset,
    LongOffset,
    ShortGeneric,
    LongGeneric,
}

impl ZoneName {
    pub(crate) fn name(self) -> &'static str {
        match self {
            ZoneName::Short => "short",
            ZoneName::Long => "long",
            ZoneName::ShortOffset => "shortOffset",
            ZoneName::LongOffset => "longOffset",
            ZoneName::ShortGeneric => "shortGeneric",
            ZoneName::LongGeneric => "longGeneric",
        }
    }
}

/// Resolved options: the fields to write.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Format {
    pub(crate) weekday: Option<Text>,
    pub(crate) year: Option<Num>,
    pub(crate) month: Option<Month>,
    pub(crate) day: Option<Num>,
    pub(crate) hour: Option<Num>,
    pub(crate) minute: Option<Num>,
    pub(crate) second: Option<Num>,
    /// Digits of the second's fraction (0–3), after the language's decimal
    /// separator.
    pub(crate) fraction: u8,
    /// `None`: the locale's.
    pub(crate) hour_cycle: Option<HourCycle>,
    pub(crate) zone_name: Option<ZoneName>,
    /// `None`: the language's ([`Calendar::resolve`]).
    pub(crate) calendar: Option<Calendar>,
    /// The `dateStyle` the fields came from, where one did: `short` may
    /// order them otherwise, `full` writes the era.
    pub(crate) date_style: Option<&'static str>,
}

impl Format {
    /// The hour cycle used: asked for, or the locale's.
    pub(crate) fn cycle(&self, dates: &Dates) -> HourCycle {
        self.hour_cycle.unwrap_or(if dates.hour12 {
            HourCycle::H12
        } else {
            HourCycle::H23
        })
    }
}

/// A day of the proleptic Gregorian calendar and a time of day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Civil {
    year: i64,
    month: u32,
    day: u32,
    /// 0 = Sunday.
    weekday: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millisecond: u32,
}

fn civil(ms: f64) -> Civil {
    let ms = ms.floor() as i64;
    let days = ms.div_euclid(86_400_000);
    let in_day = ms.rem_euclid(86_400_000) as u32;
    // Howard Hinnant's `civil_from_days`.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    Civil {
        year,
        month,
        day,
        weekday: (days + 4).rem_euclid(7) as u32,
        hour: in_day / 3_600_000,
        minute: in_day / 60_000 % 60,
        second: in_day / 1000 % 60,
        millisecond: in_day % 1000,
    }
}

fn pad2(n: impl Into<i64>) -> String {
    format!("{:02}", n.into())
}

fn num(n: impl Into<i64>, style: Num) -> String {
    match style {
        Num::Numeric => n.into().to_string(),
        Num::TwoDigit => pad2(n.into().rem_euclid(100)),
    }
}

/// A zone's offset as browsers write it: `GMT+8` / `GMT-5:30`, and with
/// `long` the zero-padded `GMT+08:00`.
fn gmt_name(offset: i32, long: bool) -> String {
    if offset == 0 {
        return "GMT".to_owned();
    }
    let sign = if offset < 0 { '-' } else { '+' };
    let (h, m) = (offset.abs() / 60, offset.abs() % 60);
    if long {
        format!("GMT{sign}{h:02}:{m:02}")
    } else if m == 0 {
        format!("GMT{sign}{h}")
    } else {
        format!("GMT{sign}{h}:{m:02}")
    }
}

/// The name `style` writes a zone by: the abbreviation (`EST`) or long name
/// (`Eastern Standard Time`) the locale writes where it has one, else the
/// offset (`GMT+5:30`, `GMT+05:30`).
fn zone_name(
    zone: Zone,
    offset: i32,
    abbr: Option<&str>,
    long: Option<&str>,
    style: ZoneName,
) -> String {
    if zone == Zone::Utc {
        return "UTC".to_owned();
    }
    match style {
        ZoneName::Short | ZoneName::ShortGeneric | ZoneName::LongGeneric => abbr
            .filter(|a| !a.is_empty())
            .map_or_else(|| gmt_name(offset, false), str::to_owned),
        ZoneName::Long => long
            .filter(|name| !name.is_empty())
            .map_or_else(|| gmt_name(offset, true), str::to_owned),
        ZoneName::ShortOffset => gmt_name(offset, false),
        ZoneName::LongOffset => gmt_name(offset, true),
    }
}

/// The parts of the time `ms` (milliseconds since the epoch), written
/// `offset` minutes east of UTC (the zone's offset at that time), the zone
/// named by `abbr` where it has one (a named zone's: `EST`) and by `long`
/// where the data has that (`Eastern Standard Time`). A second's fraction
/// follows the language's decimal separator. The fields' digits and the
/// offset's are the numbering system's; the names are the language's as
/// they are, a Korean month keeping the `1` of `1월` under `-u-nu-fullwide`.
pub(crate) fn format(
    ms: f64,
    offset: i32,
    zone: Zone,
    abbr: Option<&str>,
    long: Option<&str>,
    f: &Format,
    locale: &Locale,
) -> Vec<Part> {
    let (dates, numbers) = (&locale.dates, &locale.numbers);
    let c = civil(ms + f64::from(offset) * 60_000.0);
    let mut parts = Vec::new();
    let calendar = Calendar::resolve(f.calendar.or(locale.calendar), dates);
    let date = date_parts(&c, f, calendar, dates, numbers);
    let time = time_parts(&c, f, locale, zone, offset, abbr, long);
    let has_date = !date.is_empty();
    parts.extend(date);
    if has_date && !time.is_empty() {
        literal(&mut parts, &dates.date_time_sep);
    }
    parts.extend(time);
    parts
}

fn literal(parts: &mut Vec<Part>, text: &str) {
    if text.is_empty() {
        return;
    }
    match parts.last_mut() {
        Some(last) if last.kind == "literal" => last.value.push_str(text),
        _ => parts.push(Part {
            kind: "literal",
            value: text.to_owned(),
        }),
    }
}

fn field(parts: &mut Vec<Part>, kind: &'static str, value: String) {
    parts.push(Part { kind, value });
}

/// The first character of `name`, past a CJK weekday's prefix (`周五`:
/// `五`). A month that is a number with a unit (`10월`) has no narrower
/// form.
fn narrow(name: &str) -> String {
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return name.to_owned();
    }
    let name = name
        .trim_start_matches("星期")
        .trim_start_matches('周')
        .trim_start_matches('週')
        .trim_matches(['(', ')']);
    name.chars().next().map(String::from).unwrap_or_default()
}

fn date_parts(
    c: &Civil,
    f: &Format,
    calendar: Calendar,
    dates: &Dates,
    numbers: &Numbers,
) -> Vec<Part> {
    // Languages without names here borrow English ones.
    let names = dates.names.as_ref().unwrap_or_else(|| english_names());
    let mut parts = Vec::new();
    let buddhist = calendar == Calendar::Buddhist;
    let year = if buddhist { c.year + 543 } else { c.year };
    let text_month = matches!(f.month, Some(Month::Text(_)));
    let template = match (text_month, &dates.text) {
        (true, Some(text)) => match (f.month, &dates.text_long) {
            (Some(Month::Text(Text::Long)), Some(long)) => long,
            _ => text,
        },
        _ => match (f.date_style, &dates.short) {
            (Some("short"), Some(short)) => short,
            _ => &dates.numeric,
        },
    };
    // Chinese, Japanese and Korean separators are units (`年`): kept after
    // the last field too.
    let attach = dates.cjk;
    let fields: Vec<(Field, &str)> = template
        .iter()
        .filter(|(field, _)| match field {
            Field::Year => f.year.is_some(),
            Field::Month => f.month.is_some(),
            Field::Day => f.day.is_some(),
        })
        .map(|(field, sep)| (*field, sep.as_str()))
        .collect();
    // A month alone is written by its stand-alone name where the language
    // has one (Chinese `十月`, its narrow `10`), without the unit after it.
    let alone_month = match (fields.as_slice(), f.month) {
        ([(Field::Month, _)], Some(Month::Text(Text::Long))) => names.months_alone.as_ref(),
        ([(Field::Month, _)], Some(Month::Text(Text::Narrow))) => names.months_narrow.as_ref(),
        _ => None,
    };
    if let Some(alone) = alone_month {
        field(&mut parts, "month", alone[c.month as usize - 1].clone());
    }
    for (i, (kind, sep)) in fields.iter().enumerate() {
        if alone_month.is_some() {
            break;
        }
        match kind {
            Field::Year => {
                // The Buddhist era goes before a year alone and in the
                // full style (`พ.ศ. 2569`).
                if buddhist && (fields.len() == 1 || f.date_style == Some("full")) {
                    field(&mut parts, "era", dates.buddhist_era.clone());
                    literal(&mut parts, " ");
                }
                let style = f.year.unwrap_or(Num::Numeric);
                field(&mut parts, "year", numbers.in_digits(num(year, style)));
            }
            Field::Month => {
                // Only a number takes the numbering system's digits: a
                // name keeps its own (`1월`).
                let value = match f.month {
                    // Chinese and Japanese: a month with a name is its
                    // number and the unit after it.
                    Some(Month::Text(_))
                        if dates.cjk && names.months[c.month as usize - 1].is_empty() =>
                    {
                        numbers.in_digits(c.month.to_string())
                    }
                    // Without names: written as a number.
                    Some(Month::Text(_)) if dates.text.is_none() => {
                        numbers.in_digits(c.month.to_string())
                    }
                    Some(Month::Text(Text::Long)) => names.months[c.month as usize - 1].to_owned(),
                    Some(Month::Text(Text::Short)) => {
                        names.months_short[c.month as usize - 1].to_owned()
                    }
                    Some(Month::Text(Text::Narrow)) => match &names.months_narrow {
                        Some(narrow) => narrow[c.month as usize - 1].clone(),
                        None => narrow(&names.months_short[c.month as usize - 1]).to_uppercase(),
                    },
                    Some(Month::Num(style)) => numbers.in_digits(num(c.month, style)),
                    None => String::new(),
                };
                field(&mut parts, "month", value);
            }
            Field::Day => {
                let style = f.day.unwrap_or(Num::Numeric);
                field(&mut parts, "day", numbers.in_digits(num(c.day, style)));
            }
        }
        if attach || i + 1 < fields.len() {
            literal(&mut parts, sep);
        }
    }
    if attach {
        // `2026/10/` (year and month), `2026년 10월 `: the separator goes.
        if let Some(last) = parts.last_mut().filter(|p| p.kind == "literal") {
            let trimmed = last.value.trim_end_matches([' ', '/', '-', ',']).to_owned();
            if trimmed.is_empty() {
                parts.pop();
            } else {
                last.value = trimmed;
            }
        }
    }
    if let Some(style) = f.weekday {
        let i = c.weekday as usize;
        let name = match style {
            Text::Long => names.weekdays[i].to_owned(),
            Text::Short => names.weekdays_short[i].to_owned(),
            Text::Narrow => narrow(&names.weekdays_short[i]),
        };
        // A short weekday standing alone loses the parentheses it has in a
        // date (`金`, `(金)`).
        let name = if parts.is_empty() {
            name.trim_matches(['(', ')']).to_owned()
        } else {
            name
        };
        let weekday = Part {
            kind: "weekday",
            value: name,
        };
        if parts.is_empty() {
            parts.push(weekday);
        } else if dates.weekday_first {
            let mut out = vec![weekday];
            literal(&mut out, &dates.weekday_sep);
            out.append(&mut parts);
            parts = out;
        } else {
            literal(&mut parts, &dates.weekday_sep);
            parts.push(weekday);
        }
    }
    parts
}

fn time_parts(
    c: &Civil,
    f: &Format,
    locale: &Locale,
    zone: Zone,
    offset: i32,
    abbr: Option<&str>,
    long: Option<&str>,
) -> Vec<Part> {
    let (dates, numbers) = (&locale.dates, &locale.numbers);
    let mut parts = Vec::new();
    let cycle = f.cycle(dates);
    let twelve = matches!(cycle, HourCycle::H11 | HourCycle::H12);
    let mut clock = Vec::new();
    if let Some(style) = f.hour {
        let h = c.hour;
        let value = match cycle {
            HourCycle::H23 => h,
            HourCycle::H24 if h == 0 => 24,
            HourCycle::H24 => h,
            HourCycle::H12 if h.is_multiple_of(12) => 12,
            HourCycle::H12 => h % 12,
            HourCycle::H11 => h % 12,
        };
        let pad = style == Num::TwoDigit || (!twelve && dates.pad_hour24 && f.minute.is_some());
        field(
            &mut clock,
            "hour",
            numbers.in_digits(if pad { pad2(value) } else { value.to_string() }),
        );
    }
    if let Some(style) = f.minute {
        if !clock.is_empty() {
            literal(&mut clock, ":");
        }
        let value = if f.hour.is_some() {
            pad2(c.minute)
        } else {
            num(c.minute, style)
        };
        field(&mut clock, "minute", numbers.in_digits(value));
    }
    if let Some(style) = f.second {
        if !clock.is_empty() {
            literal(&mut clock, ":");
        }
        let value = if f.minute.is_some() {
            pad2(c.second)
        } else {
            num(c.second, style)
        };
        field(&mut clock, "second", numbers.in_digits(value));
    }
    if f.fraction > 0 {
        if !clock.is_empty() {
            literal(&mut clock, &numbers.decimal);
        }
        let digits = format!("{:03}", c.millisecond);
        field(
            &mut clock,
            "fractionalSecond",
            numbers.in_digits(digits[..usize::from(f.fraction.min(3))].to_owned()),
        );
    }
    if clock.is_empty() {
        if let Some(style) = f.zone_name {
            field(
                &mut parts,
                "timeZoneName",
                numbers.in_digits(zone_name(zone, offset, abbr, long, style)),
            );
        }
        return parts;
    }
    let alone = f.hour.is_some() && f.minute.is_none() && f.second.is_none();
    if twelve && f.hour.is_some() {
        let period = Part {
            kind: "dayPeriod",
            value: if c.hour < 12 { &dates.am } else { &dates.pm }.clone(),
        };
        if dates.period_first {
            parts.push(period);
            literal(&mut parts, &dates.period_space);
            parts.extend(clock);
            if alone {
                literal(&mut parts, dates.hour_suffix.trim_start());
            }
        } else {
            parts.extend(clock);
            literal(&mut parts, &dates.period_space);
            parts.push(period);
        }
    } else {
        parts.extend(clock);
        if alone {
            literal(&mut parts, &dates.hour_suffix);
        }
    }
    if let Some(style) = f.zone_name {
        literal(&mut parts, " ");
        field(
            &mut parts,
            "timeZoneName",
            numbers.in_digits(zone_name(zone, offset, abbr, long, style)),
        );
    }
    parts
}
