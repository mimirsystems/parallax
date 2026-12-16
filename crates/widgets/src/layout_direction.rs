// Ported from longbridge/gpui-kit crates/base/src/layout_direction.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Dropped: `LayoutDirection::system` and `init` (the system locale read through `sys_locale`: a platform default
// picked silently; the app sets the direction it shows), the logical styling helpers (`LogicalStyledExt`).

//! The app's layout direction: one global setting every widget with a horizontal sense reads (popup anchors,
//! alignment, batch 2's arrow keys). Left to right until the app sets otherwise.

use gpui::{App, Global};

/// The horizontal direction an interface is laid out and navigated in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum LayoutDirection {
    /// Left to right, the default.
    #[default]
    Ltr,
    /// Right to left, for Arabic, Hebrew, Persian, Urdu and similar scripts.
    Rtl,
}

impl From<LayoutDirection> for parallax_motion::transitions::TextDirection {
    fn from(direction: LayoutDirection) -> Self {
        match direction {
            LayoutDirection::Ltr => Self::Ltr,
            LayoutDirection::Rtl => Self::Rtl,
        }
    }
}

/// A value with a horizontal sense: its mirror image swaps left and right (or start and end). Implement it beside
/// the type, as a `match` with one arm per value.
pub(crate) trait Mirror {
    fn mirrored(self) -> Self;
}

/// The direction, and whether the app or the platform set it (`pinned`): then the language no longer decides it.
#[derive(Clone, Copy)]
struct GlobalLayoutDirection(LayoutDirection, bool);

impl Global for GlobalLayoutDirection {}

/// Languages written right to left, by BCP 47 primary subtag. Add a language with a row.
const RTL_LANGUAGES: [&str; 12] = [
    "ar", "ckb", "dv", "fa", "he", "iw", "ks", "ps", "sd", "ug", "ur", "yi",
];

impl LayoutDirection {
    /// Whether this is [`LayoutDirection::Rtl`].
    pub fn is_rtl(self) -> bool {
        self == Self::Rtl
    }

    /// The direction the application is laid out in.
    pub fn global(cx: &App) -> Self {
        cx.try_global::<GlobalLayoutDirection>()
            .map(|direction| direction.0)
            .unwrap_or_default()
    }

    /// Sets the direction for the whole application and redraws its windows. From now on the app's language no
    /// longer decides it: Android's OS report and an app that sets its own go through here.
    pub fn set_global(self, cx: &mut App) {
        self.apply(cx, true);
    }

    /// The app's language decides the direction (`Language` calls this when it changes), unless something set it
    /// ([`LayoutDirection::set_global`]). Navigators follow it too.
    pub(crate) fn follow_language(tag: &str, cx: &mut App) {
        if cx
            .try_global::<GlobalLayoutDirection>()
            .is_some_and(|d| d.1)
        {
            return;
        }
        Self::from_locale(tag).apply(cx, false);
    }

    fn apply(self, cx: &mut App, pinned: bool) {
        if cx.try_global::<GlobalLayoutDirection>().map(|d| (d.0, d.1)) == Some((self, pinned)) {
            return;
        }
        cx.set_global(GlobalLayoutDirection(self, pinned));
        parallax_motion::transitions::TextDirection::from(self).set_global(cx);
        cx.refresh_windows();
    }

    /// `value` as this direction lays it out: as is left to right, its mirror image right to left. Every widget's
    /// logical ↔ physical flip (start and end, a swipe's sides, the arrow keys' next and previous) goes through
    /// here.
    pub(crate) fn mirror<T: Mirror>(self, value: T) -> T {
        match self {
            LayoutDirection::Ltr => value,
            LayoutDirection::Rtl => value.mirrored(),
        }
    }

    /// The direction of the preferred of `locales` (BCP 47 tags in preference order, as a platform reports
    /// them): the first locale decides, as Android's `LocaleList` preference order does.
    pub fn from_locales(locales: &[impl AsRef<str>]) -> Self {
        locales
            .first()
            .map(|locale| Self::from_locale(locale.as_ref()))
            .unwrap_or_default()
    }

    /// The direction of a BCP 47 locale such as `ar-EG`, `he` or `en_US`.
    pub fn from_locale(locale: &str) -> Self {
        let language = locale.split(['-', '_', '.']).next().unwrap_or_default();
        if RTL_LANGUAGES
            .iter()
            .any(|rtl| language.eq_ignore_ascii_case(rtl))
        {
            Self::Rtl
        } else {
            Self::Ltr
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_direction_table() {
        let rows = [
            ("ar-EG", LayoutDirection::Rtl),
            ("he", LayoutDirection::Rtl),
            ("fa_IR.UTF-8", LayoutDirection::Rtl),
            ("en_US", LayoutDirection::Ltr),
            ("", LayoutDirection::Ltr),
        ];
        for (locale, direction) in rows {
            assert_eq!(LayoutDirection::from_locale(locale), direction, "{locale}");
        }
    }

    #[test]
    fn locales_direction_follows_preference_order() {
        let rows: [(&[&str], LayoutDirection); 4] = [
            (&["ar-EG", "en"], LayoutDirection::Rtl),
            (&["en", "ar"], LayoutDirection::Ltr),
            (&[], LayoutDirection::Ltr),
            (&["ur-PK"], LayoutDirection::Rtl),
        ];
        for (locales, direction) in rows {
            assert_eq!(
                LayoutDirection::from_locales(locales),
                direction,
                "{locales:?}"
            );
        }
    }
}
