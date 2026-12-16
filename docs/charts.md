# Charts

Up: [widgets](widgets.md) · See also: [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md), [theme](widgets-theme.md)

`parallax-charts` (`plugins/charts`, on the facade only): line, area, bar, pie, radar, candlestick and sankey charts and the
plot primitives under them (scales, shapes, axes, grids, labels, the hover tooltip). Ported from GPUI Kit (`e226cb2`),
near-verbatim; only the glue is ours.

- **Colours and motion are the theme's**: `Theme::charts` ([`ChartTokens`](../crates/widgets/src/theme_charts.rs)) holds the five
  series colours (the primary hue turned by the golden step), the grid, the rising and falling candle colours, the hover
  pointer spring, the hover fade in and out, and the first-paint appear. Every default derives from the colour and motion roles.
- **`kit_glue`** (`plugins/charts/src/kit_glue.rs`) is everything the ported files take from GPUI Kit's other crates: the keyed
  `transition` and `spring` on `parallax-motion`'s `Motion`, `h_flex`, `v_flex`, `Colorize::mix`, `popover_style`.
- Their `#[derive(IntoPlot)]` is an `impl IntoElement` after each chart. Their `Chart.*` strings are `i18n::Text` rows.
- Tests are copied to `third_party/gpui-kit/tests/charts/`, not built.

Touch: the plots have hover tracking and a long press (`LongPressEvent`) in `PlotElement`, nothing else; no pinch or pan of a
chart. To check on phones: the tooltip on a long press, label sizes against the touch target, and the sankey on a narrow screen.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
