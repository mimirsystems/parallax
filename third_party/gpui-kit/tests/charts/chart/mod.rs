#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{Hsla, SharedString, TestAppContext, blue, div, green, point, px, red, size};

    use super::TooltipContent;
    use crate::{
        chart::PieChart,
        plot::{Plot, tooltip::Tooltip},
    };

    fn chart() -> PieChart<f32> {
        PieChart::new([1., 2.])
    }

    #[test]
    fn a_zero_tick_margin_labels_every_item_instead_of_panicking() {
        assert_eq!(super::labeled_items(3, None, 0), vec![true, true, true]);
    }

    #[test]
    fn a_labelled_chart_is_an_image_named_by_its_label() {
        use gpui::{Element as _, IntoElement as _, Role, accesskit};

        assert_eq!(chart().into_element().a11y_role(), None);

        let named = chart()
            .accessibility_label("Sales by region")
            .into_element();
        assert_eq!(named.a11y_role(), Some(Role::Image));
        let mut node = accesskit::Node::new(Role::Image);
        named.write_a11y_info(&mut node);
        assert_eq!(node.label(), Some("Sales by region"));
    }

    /// The whole point of the default: a chart nobody gave an id to is still
    /// interactive, because every caller forgot to ask for it.
    #[test]
    fn a_chart_is_interactive_without_being_given_an_id() {
        assert!(Plot::id(&chart()).is_some());
    }

    /// Two construction sites must not share hover state or a path cache.
    #[test]
    fn charts_built_at_different_sites_get_different_ids() {
        assert_ne!(
            Plot::id(&PieChart::new([1.])),
            Plot::id(&PieChart::new([1.]))
        );
    }

    /// One site reached twice is one id — the caveat `id` exists for.
    #[test]
    fn charts_built_at_one_site_share_an_id() {
        assert_eq!(Plot::id(&chart()), Plot::id(&chart()));
    }

    /// The escape hatch: a chart turned off has no hitbox, so nothing above it
    /// has to fight it for the cursor, but it keeps its id for its appear and
    /// its caches.
    #[test]
    fn a_chart_turned_off_keeps_its_id_but_not_its_hitbox() {
        let off = chart().interactive(false);
        assert!(!Plot::interactive(&off));
        assert!(Plot::id(&off).is_some());
        assert_eq!(
            Plot::id(&chart().id("pie").interactive(false)),
            Some("pie".into())
        );
    }

    /// Without a key a chart appears once; a key names the generation that
    /// replays it.
    #[test]
    fn an_appear_key_replays_the_appear() {
        assert_eq!(Plot::appear_generation(&chart()), Some(0));
        assert_eq!(Plot::appear_generation(&chart().appear(false)), None);
        let a = Plot::appear_generation(&chart().appear_key("AAPL.US"));
        let b = Plot::appear_generation(&chart().appear_key("TSLA.US"));
        assert_ne!(a, b);
        assert_eq!(a, Plot::appear_generation(&chart().appear_key("AAPL.US")));
    }

    /// Only a label on the axis's last point hugs the right edge; the last item
    /// of data laid out for more points sits mid-axis and stays centered.
    #[test]
    fn only_the_last_point_right_aligns_its_label() {
        use gpui::{Hsla, TextAlign};

        use super::{build_point_x_labels, point_range};
        use crate::plot::scale::ScalePoint;

        let data = ["a", "b", "c"];
        let align = |point_count| {
            let x = ScalePoint::new(
                data.to_vec(),
                point_range(0., 100., data.len(), point_count),
            );
            build_point_x_labels(
                &data,
                &|d: &&'static str| *d,
                &x,
                point_count,
                &[true; 3],
                Hsla::default(),
            )
            .into_iter()
            .map(|label| label.align)
            .collect::<Vec<_>>()
        };

        assert_eq!(
            align(3),
            [TextAlign::Left, TextAlign::Center, TextAlign::Right]
        );
        assert_eq!(
            align(5),
            [TextAlign::Left, TextAlign::Center, TextAlign::Center]
        );
    }

    #[test]
    fn a_named_id_replaces_the_default() {
        assert_eq!(
            Plot::id(&chart().id("pie")),
            Some(gpui::ElementId::Name("pie".into()))
        );
    }

    /// The default five ticks put the grid where it always was: four lines
    /// splitting the plot, the baseline left to the x axis.
    #[test]
    fn the_default_ticks_keep_the_grid_in_place() {
        let axes = super::PointAxes::default();
        let mut rows = axes.tick_positions(100.);
        rows.pop();
        assert_eq!(rows, vec![0., 25., 50., 75.]);
    }

    #[test]
    fn a_label_count_spreads_labels_from_the_first_item_to_the_last() {
        use super::labeled_items;

        let shown = |len, count| {
            labeled_items(len, Some(count), 1)
                .iter()
                .enumerate()
                .filter_map(|(i, &on)| on.then_some(i))
                .collect::<Vec<_>>()
        };
        assert_eq!(shown(11, 3), vec![0, 5, 10]);
        assert_eq!(shown(10, 2), vec![0, 9]);
        assert_eq!(shown(3, 5), vec![0, 1, 2]);
        assert_eq!(shown(4, 1), vec![0]);
        assert!(shown(4, 0).is_empty());

        // Without a count the stride still decides.
        assert_eq!(labeled_items(4, None, 2), vec![false, true, false, true]);
    }

    /// A tick label reads the value its height stands for, so the top one reads
    /// past the highest value by the padding above it.
    #[test]
    fn a_tick_reads_the_value_at_its_height() {
        use super::point_value_scale;

        let (_, extent) = point_value_scale([10., 20.], None, 110., (10., 0.));
        assert_eq!(extent.value_at(110.), 0.);
        assert_eq!(extent.value_at(10.), 20.);
        assert!((extent.value_at(0.) - 22.).abs() < 1e-4);
        assert_eq!(extent.position_of(20.), Some(10.));

        let (_, extent) = point_value_scale([0.], Some((100., 200.)), 100., (0., 0.));
        assert_eq!(extent.value_at(0.), 200.);
        assert_eq!(extent.position_of(150.), Some(50.));
    }

    /// A NaN or infinite value has no place on the axis: one must not take
    /// the scale's min/max with it, which would flatten every point.
    #[test]
    fn a_non_finite_value_does_not_poison_the_value_axis() {
        use super::point_value_scale;
        use crate::plot::scale::Scale;

        let (scale, extent) =
            point_value_scale([f64::NAN, f64::INFINITY, 10., 20.], None, 100., (0., 0.));
        assert_eq!(scale.tick(&0.), Some(100.));
        assert_eq!(scale.tick(&10.), Some(50.));
        assert_eq!(scale.tick(&20.), Some(0.));
        assert_eq!(extent.value_at(100.), 0.);
        assert_eq!(extent.value_at(0.), 20.);

        // Nothing finite to fit: a flat zero axis rather than an inverted one.
        let (scale, extent) = point_value_scale([f64::NAN], None, 100., (0., 0.));
        assert_eq!(scale.tick(&0.), None);
        assert_eq!(extent.value_at(0.), 0.);
    }

    /// Unset, the tooltip reads the chart's own title and the raw number;
    /// set, the caller's text replaces both.
    #[test]
    fn tooltip_text_falls_back_to_the_chart_own() {
        let mut content = TooltipContent::<f64>::default();
        assert_eq!(
            content.title_text(&1., Some("Jan".into())),
            Some("Jan".into())
        );
        assert_eq!(content.title_text(&1., None), None);
        assert_eq!(content.value_text(&1., 0, 1234.5).as_ref(), "1234.5");

        content.set_title(|d| format!("Day {d}").into());
        content.set_value(|_, _, value| format!("${value:.2}").into());
        assert_eq!(content.title_text(&3., None), Some("Day 3".into()));
        assert_eq!(content.value_text(&3., 0, 1234.5).as_ref(), "$1234.50");
    }

    /// Rows read the caller's value text and color, one per series, each told
    /// which row it is.
    #[gpui::test]
    fn tooltip_fill_writes_each_row_with_the_value_color(cx: &mut TestAppContext) {
        let mut content = TooltipContent::<f64>::default();
        content.set_value(|_, ix, value| format!("{ix}: {value:+}").into());
        content.set_value_color(|_, _, value| if value >= 0. { green() } else { red() });
        let cx = cx.add_empty_window();
        let tooltip = cx
            .update(|window, cx| {
                content.apply(
                    Tooltip::new(point(px(0.), px(0.)), size(px(100.), px(100.))),
                    &1.,
                    || Some("Jan".into()),
                    || Some([(blue(), "Open".into(), 2.), (blue(), "Close".into(), -1.)]),
                    window,
                    cx,
                )
            })
            .expect("rows are given");

        assert_eq!(tooltip.title_for_test().map(|t| t.as_ref()), Some("Jan"));
        assert_eq!(
            tooltip.rows_for_test(),
            vec![
                ("0: +2".into(), Some(green())),
                ("1: -1".into(), Some(red()))
            ]
        );
    }

    /// Without a title of the chart's or the caller's, the tooltip has none, as a
    /// radar with element labels shows.
    #[gpui::test]
    fn tooltip_fill_leaves_the_title_off_without_one(cx: &mut TestAppContext) {
        let content = TooltipContent::<f64>::default();
        let cx = cx.add_empty_window();
        let tooltip = cx
            .update(|window, cx| {
                content.apply(
                    Tooltip::new(point(px(0.), px(0.)), size(px(100.), px(100.))),
                    &1.,
                    || None,
                    || Some([(blue(), "Alpha".into(), 80.)]),
                    window,
                    cx,
                )
            })
            .expect("rows are given");

        assert!(tooltip.title_for_test().is_none());
        assert_eq!(tooltip.rows_for_test(), vec![("80".into(), None)]);
    }

    /// A caller's own content replaces the title and rows, which are never built,
    /// so a series without a value doesn't hide it.
    #[gpui::test]
    fn tooltip_fill_renders_the_caller_content_without_building_rows(cx: &mut TestAppContext) {
        let mut content = TooltipContent::<f64>::default();
        content.set_title(|_| "Caller".into());
        content.set_content(|_, _, _| div());
        let built = Cell::new(false);
        let cx = cx.add_empty_window();
        let tooltip = cx.update(|window, cx| {
            content.apply(
                Tooltip::new(point(px(0.), px(0.)), size(px(100.), px(100.))),
                &1.,
                || {
                    built.set(true);
                    Some("Jan".into())
                },
                || -> Option<[(Hsla, SharedString, f64); 0]> {
                    built.set(true);
                    None
                },
                window,
                cx,
            )
        });

        let tooltip = tooltip.expect("the caller renders");
        assert!(!built.get());
        assert!(tooltip.title_for_test().is_none());
        assert!(tooltip.rows_for_test().is_empty());
    }

    /// Painting all candles in one layer keeps them clipped by the reveal mask,
    /// above the axis and grid, wick-before-body within each candle, and below
    /// the hover highlight and tooltip.
    #[gpui::test]
    fn candlestick_layer_stays_above_grid_and_below_tooltip_under_reveal(cx: &mut TestAppContext) {
        use std::time::Duration;

        use gpui::{
            Background, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
        };

        use crate::{ActiveTheme as _, chart::CandlestickChart};

        struct View;
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().child(
                    CandlestickChart::new(0..6usize)
                        .id("layer-order")
                        .x(|i| SharedString::from(format!("d{i}")))
                        .open(|i| 10. + *i as f64)
                        .high(|i| 14. + *i as f64)
                        .low(|i| 7. + *i as f64)
                        .close(|i| 10. + *i as f64 + if i % 2 == 0 { 2. } else { -2. })
                        .bullish(green())
                        .bearish(red())
                        .tooltip_content(|_, _, _| div().size(px(12.)).bg(blue())),
                )
            }
        }

        cx.update(|cx| {
            crate::init(cx);
            gpui_base::Theme::global_mut(cx).plot = gpui_base::PlotTheme::new().with_motion(
                gpui_base::PlotMotion::default().with_appear(
                    gpui_base::motion::Transition::new(Duration::from_millis(400))
                        .easing(gpui_base::motion::Easing::Linear),
                ),
            );
        });
        let (_, cx) = cx.add_window_view(|_, _| View);
        let bull: Background = green().into();
        let bear: Background = red().into();
        let tip: Background = blue().into();
        let is_candle = |bg: &Background| *bg == bull || *bg == bear;

        // Prime the appear transition, then sample halfway through it.
        cx.update(crate::test_redraw);
        cx.executor().advance_clock(Duration::from_millis(200));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            crate::test_redraw(window, cx);
            let candle_quads = window
                .painted_quads()
                .iter()
                .filter(|q| is_candle(&q.background))
                .count();
            assert!(
                (1..12).contains(&candle_quads),
                "halfway reveal clips the candle layer (got {candle_quads} of 12 quads)"
            );
        });

        // Finish appearing and hover a candle: grid precedes candles, each wick
        // precedes its body, and the tooltip overlay follows all candles.
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.simulate_mouse_move(point(px(200.), px(100.)), None, Default::default());
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            crate::test_redraw(window, cx);
            let border: Background = cx.theme().border.into();
            let quads = window.painted_quads();
            let last_grid = quads
                .iter()
                .rposition(|q| q.background == border)
                .expect("axis and grid quads");
            let candle_ixs: Vec<usize> = quads
                .iter()
                .enumerate()
                .filter_map(|(i, q)| is_candle(&q.background).then_some(i))
                .collect();
            assert_eq!(candle_ixs.len(), 12, "all 6 wicks and 6 bodies paint");
            assert!(last_grid < candle_ixs[0], "candles paint above the grid");

            for (candle, pair) in candle_ixs.chunks_exact(2).enumerate() {
                let (wick, body) = (&quads[pair[0]], &quads[pair[1]]);
                let expected = if candle % 2 == 0 { bull } else { bear };
                assert_eq!(wick.background, expected);
                assert_eq!(body.background, expected);
                assert!(
                    wick.bounds.size.width < body.bounds.size.width
                        && wick.bounds.size.height > body.bounds.size.height,
                    "wick paints before body for candle {candle}"
                );
            }

            let tip_ix = quads
                .iter()
                .position(|q| q.background == tip)
                .expect("hovered tooltip content paints");
            assert!(
                *candle_ixs.last().unwrap() < tip_ix,
                "tooltip paints above the candle layer"
            );
        });
    }
}
