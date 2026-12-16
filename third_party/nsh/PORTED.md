# Code ported from Native Shell

Native Shell ([longbridge/nsh](https://github.com/longbridge/nsh)) is Apache-2.0 (see `LICENSE` here, its
`LICENSE-APACHE`). `parallax-widgets` ships it as `LICENSE-NSH`. Every file that ports or
adapts Native Shell code gets one row, with what it left out (AGENTS.md porting rules 3, 4 and 10 apply as for Flutter).
Pinned commit: `e7587d98f1ed9cea606ab1050b506f39423edbb2`. When Native Shell moves, diff each row's file between the
pinned commit and the new one and port the fixes.

| Native Shell path | Commit | Parallax path | Kind (port / oracle) | Dropped parts |
|---|---|---|---|---|
| `crates/nsh-js/src/web/format/locale.rs` | `e7587d9` | `crates/widgets/src/i18n/format/locale.rs` | port | the tests and their `all_languages`/`resolve` helpers. Changed: `nsh_core::platform::Locale` is `Tag`; English data from `format::ENGLISH` |
| `crates/nsh-js/src/web/format/number.rs` | `e7587d9` | `crates/widgets/src/i18n/format/number.rs` | port | the tests. Changed: `Format::DEFAULT` is not test-only |
| `crates/nsh-js/src/web/format/date.rs` | `e7587d9` | `crates/widgets/src/i18n/format/date.rs` | port | the tests |
| `crates/nsh-js/src/web/format/numbering.rs`, `plural.rs`, `relative.rs`, `list.rs` | `e7587d9` | `crates/widgets/src/i18n/format/` (same names) | port | the tests |
| `crates/nsh-js/src/web/format/mod.rs` (`Part`, `join`) | `e7587d9` | `crates/widgets/src/i18n/format/mod.rs` | port | the rest of the file (the `Intl` objects, option reading, the JavaScript binding), `zone.rs` (named time zones) and `collate.rs` |
| `crates/nsh-core/src/platform.rs` (`Locale`) | `e7587d9` | `crates/widgets/src/i18n/format/tag.rs` (`Tag`) | port | `right_to_left` (Parallax's `LayoutDirection` has it), the locale settings |
| `crates/nsh-i18n/data/*.json` | `e7587d9` | `crates/widgets/src/i18n/data/*.json` | port (data, unchanged) | nothing. One file per language; a `language-xx` feature of `parallax-widgets` includes each |
| `crates/nsh-i18n/src/lib.rs` (`LANGUAGES`, `language_data`), `crates/nsh-core/src/i18n.rs` (the fallback chain `zh-Hant-TW`, `zh-Hant`, `zh`, `en`) | `e7587d9` | `crates/widgets/src/i18n.rs`, `i18n/format/mod.rs` (`LANGUAGE_DATA`) | oracle | the bundler side (`build` feature, `bundle_json`, zones), `Translations` (rust-i18n's own backend does the app's), the JavaScript runtime's `t!` |
