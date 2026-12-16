#[cfg(test)]
mod tests {
    use super::super::state::PanelInfo;
    use super::*;
    use gpui::{
        AppContext as _, Context, Empty, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
        TestAppContext, Window,
    };

    struct Probe {
        focus_handle: FocusHandle,
        visible: bool,
    }

    impl Panel for Probe {
        fn panel_name(&self) -> &'static str {
            "Probe"
        }

        fn visible(&self, _: &App) -> bool {
            self.visible
        }
    }

    impl EventEmitter<PanelEvent> for Probe {}
    impl Focusable for Probe {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }
    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Empty
        }
    }

    #[gpui::test]
    fn a_panel_entity_answers_through_the_object_safe_view(cx: &mut TestAppContext) {
        let panel = cx.new(|cx| Probe {
            focus_handle: cx.focus_handle(),
            visible: false,
        });
        let view: Arc<dyn PanelView> = Arc::new(panel.clone());

        cx.read(|cx| {
            assert_eq!(view.panel_name(cx), "Probe");
            assert_eq!(view.visible(cx), false);
            assert_eq!(view.panel_id(cx), PanelId::from(panel.entity_id()));
        });
    }

    #[gpui::test]
    fn the_default_dump_records_only_the_panel_name(cx: &mut TestAppContext) {
        let panel = cx.new(|cx| Probe {
            focus_handle: cx.focus_handle(),
            visible: true,
        });
        let state = cx.read(|cx| panel.read(cx).dump(cx));

        assert_eq!(state.panel_name, "Probe");
        assert!(state.children.is_empty());
        assert_eq!(state.info, PanelInfo::panel(serde_json::Value::Null));
    }
}
