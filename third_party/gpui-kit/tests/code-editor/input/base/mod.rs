#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_accepts_application_owned_content_and_style() {
        let _ = InputBase::new("input")
            .focused(true)
            .disabled(false)
            .styles(|styles| {
                styles
                    .focused(|style| style.border_1())
                    .disabled(|style| style.opacity(0.5))
            })
            .child("value")
            .opacity(0.8);
    }

    #[test]
    fn semantic_state_styles_override_the_normal_style() {
        let focused = InputBase::new("focused")
            .focused(true)
            .border_color(gpui::red())
            .styles(|styles| styles.focused(|style| style.border_color(gpui::blue())));
        assert_eq!(focused.resolved_style().border_color, Some(gpui::blue()));

        let disabled = InputBase::new("disabled")
            .focused(true)
            .disabled(true)
            .opacity(1.)
            .styles(|styles| {
                styles
                    .focused(|style| style.opacity(0.8))
                    .disabled(|style| style.opacity(0.5))
            });
        assert_eq!(disabled.resolved_style().opacity, Some(0.5));
    }

    #[gpui::test]
    fn semantic_owner_downgrades_implicit_role_to_presentational(cx: &mut gpui::TestAppContext) {
        use gpui::{AppContext as _, Element as _, Render};

        struct Empty;
        impl Render for Empty {
            fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
                div()
            }
        }

        let owner = cx.update(|cx| cx.new(|_| ()).entity_id());
        let (_, cx) = cx.add_window_view(|_, _| Empty);
        cx.update(|window, cx| {
            let default_frame = InputBase::new("default").render(window, cx).into_element();
            assert_eq!(default_frame.a11y_role(), Some(Role::TextInput));

            let delegated = InputBase::new("delegated")
                .semantic_owner(owner)
                .render(window, cx)
                .into_element();
            assert_eq!(delegated.a11y_role(), None);

            let explicit_after = InputBase::new("explicit-after")
                .semantic_owner(owner)
                .role(Role::Group)
                .render(window, cx)
                .into_element();
            assert_eq!(explicit_after.a11y_role(), Some(Role::Group));

            let explicit_before = InputBase::new("explicit-before")
                .role(Role::Group)
                .semantic_owner(owner)
                .render(window, cx)
                .into_element();
            assert_eq!(explicit_before.a11y_role(), Some(Role::Group));

            let explicit_presentational = InputBase::new("explicit-presentational")
                .semantic_owner(owner)
                .role(crate::RoleOverride::Presentational)
                .render(window, cx)
                .into_element();
            assert_eq!(explicit_presentational.a11y_role(), None);
        });
    }
}
