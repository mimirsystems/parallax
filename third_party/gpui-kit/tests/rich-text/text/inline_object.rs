#[cfg(test)]
mod tests {
    use super::super::inline::test_draw::in_prepaint;
    use super::*;

    #[test]
    fn native_padding_and_fixed_size_are_measured_without_fake_scaling() {
        let mut app = gpui::TestApp::new();
        in_prepaint(&mut app, |window, cx| {
            let native = InlineElement::new(
                div()
                    .px(px(4.))
                    .py(px(2.))
                    .child(div().w(px(40.)).h(px(10.))),
            )
            .with_baseline(px(10.));
            let measured = MeasuredInlineObject::measure(
                "badge",
                Some(native),
                &TextStyle::default(),
                window,
                cx,
            );
            assert_eq!(measured.metrics.size, size(px(48.), px(14.)));
            assert_eq!(measured.metrics.baseline, px(10.));
            let narrow = measured.fit_text(Some(px(20.)));
            assert_eq!(narrow.metrics.size, size(px(48.), px(14.)));
        });
    }

    #[test]
    fn invalid_baseline_uses_text_fallback_and_zero_width_remains_finite() {
        let mut app = gpui::TestApp::new();
        in_prepaint(&mut app, |window, cx| {
            for baseline in [px(f32::NAN), px(-1.), px(30.)] {
                let native =
                    InlineElement::new(div().w(px(20.)).h(px(20.))).with_baseline(baseline);
                let measured = MeasuredInlineObject::measure(
                    "fallback",
                    Some(native),
                    &TextStyle::default(),
                    window,
                    cx,
                );
                assert!(measured.content.is_none());
                assert!(measured.metrics.is_valid());
                let zero = measured.fit_text(Some(px(0.)));
                assert_eq!(zero.metrics.size, size(px(0.), px(0.)));
                assert_eq!(zero.metrics.baseline, px(0.));
            }
        });
    }

    #[test]
    fn atomic_wrapper_does_not_mislabel_native_controls_as_images() {
        let mut app = gpui::TestApp::new();
        let mut window = app.open_window(|_, _| gpui::Empty);
        window.update(|_, window, cx| {
            let measured =
                MeasuredInlineObject::measure("member", None, &TextStyle::default(), window, cx);
            let object = InlineObject::new(
                "member",
                "member".into(),
                "Member profile".into(),
                measured,
                Arc::default(),
                Bounds::default(),
                crate::text::state::ParagraphRows::single(Bounds::default()),
            );
            let mut accessible = gpui::accesskit::Node::new(Role::Unknown);
            object.write_a11y_info(&mut accessible);
            assert_eq!(accessible.role(), Role::GenericContainer);
            assert_eq!(accessible.label(), Some("Member profile"));
        });
    }
}
