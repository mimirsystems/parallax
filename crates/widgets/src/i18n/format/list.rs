// Ported from longbridge/nsh crates/nsh-js/src/web/format/list.rs @ e7587d98. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/nsh/LICENSE. Left out: the JavaScript binding and the tests (third_party/nsh/PORTED.md).
//! List formatting (`Intl.ListFormat`): a list joined with the language's
//! conjunction (`apples, oranges and pears`), disjunction (`tea or coffee`)
//! or unit separator (`10 m`), from CLDR's list patterns (`locale.rs`).
//! The output is a list of parts (`formatToParts`); `format` joins them.

use super::{
    Part,
    locale::{Joint, Lists},
};

/// What a list is joined with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Type {
    Conjunction,
    Disjunction,
    Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Style {
    Long,
    Short,
    Narrow,
}

/// Resolved options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Format {
    pub(crate) kind: Type,
    pub(crate) style: Style,
}

impl Format {
    fn patterns<'a>(&self, lists: &'a Lists) -> &'a Joint {
        let patterns = match self.kind {
            Type::Conjunction => &lists.conjunction,
            Type::Disjunction => &lists.disjunction,
            Type::Unit => &lists.unit,
        };
        match self.style {
            Style::Long => &patterns.long,
            Style::Short => &patterns.short,
            Style::Narrow => &patterns.narrow,
        }
    }
}

/// The separator of a pattern (`{0}` and `{1}` are the items).
fn separator(pattern: &str) -> &str {
    pattern
        .strip_prefix("{0}")
        .and_then(|p| p.strip_suffix("{1}"))
        .unwrap_or(pattern)
}

/// `items`, joined as `format` asks.
pub(crate) fn format(items: &[String], format: &Format, lists: &Lists) -> Vec<Part> {
    let patterns = format.patterns(lists);
    let element = |s: &str| Part {
        kind: "element",
        value: s.to_owned(),
    };
    let literal = |s: &str| Part {
        kind: "literal",
        value: s.to_owned(),
    };
    match items {
        [] => Vec::new(),
        [one] => vec![element(one)],
        [first, second] => vec![
            element(first),
            literal(separator(&patterns.pair)),
            element(second),
        ],
        [first, second, rest @ ..] => {
            let mut parts = vec![
                element(first),
                literal(separator(&patterns.start)),
                element(second),
            ];
            let last = rest.len() - 1;
            for item in &rest[..last] {
                parts.push(literal(separator(&patterns.middle)));
                parts.push(element(item));
            }
            parts.push(literal(separator(&patterns.end)));
            parts.push(element(&rest[last]));
            parts
        }
    }
}
