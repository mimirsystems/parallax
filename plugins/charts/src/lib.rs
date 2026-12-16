//! Charts for a Parallax app: line, area, bar, pie, radar, candlestick and sankey, and the plot primitives under them
//! (scales, shapes, axes, grids, labels, hover tooltips). Ported from GPUI Kit (docs/charts.md); their colours and
//! motion are `Theme::charts`.
#![allow(
    clippy::type_complexity,
    clippy::collapsible_if,
    clippy::needless_range_loop,
    clippy::explicit_auto_deref,
    clippy::needless_borrow,
    reason = "GPUI Kit's code kept as written, so its fixes diff in"
)]

pub mod chart;

mod kit_glue;
pub(crate) use parallax::widgets::ActiveTheme;
pub mod plot;

pub use chart::{
    AreaChart, BarChart, CandlestickChart, LineChart, PieChart, RadarChart, RadarLabel,
    SankeyChart, SankeyLabel,
};
