#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, IntoElement, Render, TestAppContext, div};

    struct Empty;

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn a_label_is_shaped_at_its_own_weight(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| Empty);
        window
            .update(cx, |_, window, _| {
                let text = SharedString::from("14:30");
                let color = Hsla::default();
                assert_eq!(
                    label_run(&text, color, FontWeight::BOLD, window)
                        .font
                        .weight,
                    FontWeight::BOLD
                );
                assert_eq!(
                    label_run(&text, color, FontWeight::NORMAL, window)
                        .font
                        .weight,
                    FontWeight::NORMAL
                );
            })
            .unwrap();
    }
}
