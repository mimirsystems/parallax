// Ported from longbridge/gpui-kit crates/component/src/highlighter/diagnostic_styles.rs @ e226cb2. Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE. Changed: the colours are `Theme::feedback`'s status colours (the hint is the muted text colour), not the
// highlight theme's.
use crate::ActiveTheme as _;
use crate::input::DiagnosticSeverity;
use parallax::gpui::{App, Hsla};

/// The text colour of a diagnostic of `severity`.
pub(crate) fn diagnostic_foreground(severity: DiagnosticSeverity, cx: &App) -> Hsla {
    let theme = cx.theme();
    let status = &theme.feedback.status;
    match severity {
        DiagnosticSeverity::Error => status.danger.fill,
        DiagnosticSeverity::Warning => status.warning.fill,
        DiagnosticSeverity::Info => status.info.fill,
        DiagnosticSeverity::Hint => theme.colors.muted_foreground,
    }
}

/// The fill behind a diagnostic: its colour, faint.
pub(crate) fn diagnostic_background(severity: DiagnosticSeverity, cx: &App) -> Hsla {
    Hsla {
        a: 0.12,
        ..diagnostic_foreground(severity, cx)
    }
}

/// The outline of a diagnostic: its colour, half strength.
pub(crate) fn diagnostic_border(severity: DiagnosticSeverity, cx: &App) -> Hsla {
    Hsla {
        a: 0.5,
        ..diagnostic_foreground(severity, cx)
    }
}
