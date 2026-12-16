#[cfg(test)]
mod tests {
    use std::{cell::RefCell, ops::Deref as _, time::Duration};

    use gpui::{
        AppContext as _, Modifiers, Render, Task, TestAppContext, VisualTestContext, div, point, px,
    };

    use super::*;
    use crate::{IndexPath, Root, input::Input, list::ListItem};

    const ALL: [&str; 4] = [
        "cpu.load",
        "cpu.temperature",
        "memory.used",
        "disk.cpu_wait",
    ];

    /// Searches `ALL`; with `latency`, after a timer, as a remote search does.
    struct Delegate {
        input: Entity<InputState>,
        items: Vec<&'static str>,
        selected: Option<IndexPath>,
        latency: Duration,
        write: Write,
        started: Rc<RefCell<Vec<String>>>,
    }

    impl ListDelegate for Delegate {
        type Item = ListItem;

        fn perform_search(
            &mut self,
            query: &str,
            window: &mut Window,
            cx: &mut Context<ListState<Self>>,
        ) -> Task<()> {
            let find = |query: &str| {
                ALL.into_iter()
                    .filter(|item| item.contains(query) && *item != query)
                    .collect::<Vec<_>>()
            };
            if self.latency.is_zero() {
                self.started.borrow_mut().push(query.to_string());
                self.items = find(query);
                return Task::ready(());
            }
            let (query, latency, started) = (query.to_string(), self.latency, self.started.clone());
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(latency).await;
                started.borrow_mut().push(query.clone());
                _ = this.update(cx, |this, cx| {
                    this.delegate_mut().items = find(&query);
                    cx.notify();
                });
            })
        }

        fn items_count(&self, _: usize, _: &App) -> usize {
            self.items.len()
        }

        fn render_item(
            &mut self,
            ix: IndexPath,
            _: &mut Window,
            _: &mut Context<ListState<Self>>,
        ) -> Option<ListItem> {
            let item = self.items.get(ix.row)?;
            Some(ListItem::new(ix.row).child(*item))
        }

        fn set_selected_index(
            &mut self,
            ix: Option<IndexPath>,
            _: &mut Window,
            _: &mut Context<ListState<Self>>,
        ) {
            self.selected = ix;
        }

        fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<ListState<Self>>) {
            if self.write != Write::InConfirm {
                return;
            }
            let Some(item) = self.selected.and_then(|ix| self.items.get(ix.row)) else {
                return;
            };
            self.input
                .update(cx, |input, cx| input.replace_all(*item, window, cx));
        }
    }

    /// Where the accepted value is written.
    #[derive(Clone, Copy, Default, PartialEq)]
    enum Write {
        /// In the delegate's `confirm`, before the list reports the accept.
        #[default]
        InConfirm,
        /// In a `ListEvent::Confirm` subscription that hears it before the popup.
        OnEventFirst,
        /// In a `ListEvent::Confirm` subscription that hears it after the popup.
        OnEventLast,
    }

    #[derive(Clone, Copy, Default)]
    struct Mode {
        disabled: bool,
        readonly: bool,
        unfocused: bool,
        latency: Duration,
        write: Write,
    }

    struct Harness {
        input: Entity<InputState>,
        list: Entity<ListState<Delegate>>,
        mode: Mode,
    }

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                div().w(px(300.)).child(
                    Input::new(&self.input)
                        .list(&self.list)
                        .disabled(self.mode.disabled)
                        .readonly(self.mode.readonly),
                ),
            )
        }
    }

    struct Fixture {
        input: Entity<InputState>,
        started: Rc<RefCell<Vec<String>>>,
        entered: Rc<std::cell::Cell<usize>>,
        cx: VisualTestContext,
    }

    impl Fixture {
        fn draw(&mut self) {
            self.cx.run_until_parked();
            self.cx.update(|window, cx| window.draw(cx).clear(cx));
        }

        fn wait(&mut self, ms: u64) {
            self.cx.executor().advance_clock(Duration::from_millis(ms));
            self.draw();
        }

        fn typed(&mut self, text: &str) {
            self.cx.simulate_input(text);
            self.draw();
        }

        fn keys(&mut self, keys: &str) {
            for key in keys.split(' ') {
                self.cx.simulate_keystrokes(key);
                self.draw();
            }
        }

        fn value(&mut self) -> String {
            self.input
                .read_with(&self.cx, |input, _| input.value().to_string())
        }

        fn click_first_row(&mut self) {
            let field_bottom = self.cx.update(|window, _| window.rem_size() * 2.25);
            self.cx
                .simulate_click(point(px(40.), field_bottom + px(16.)), Modifiers::default());
            self.draw();
        }

        fn input_focused(&mut self) -> bool {
            let input = self.input.clone();
            self.cx
                .update(|window, cx| input.focus_handle(cx).is_focused(window))
        }
    }

    fn mount(cx: &mut TestAppContext, mode: Mode) -> Fixture {
        cx.update(crate::init);
        let started: Rc<RefCell<Vec<String>>> = Default::default();
        let slot = Rc::new(RefCell::new(None));
        let (captured, log) = (slot.clone(), started.clone());
        let window = cx.add_window(move |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx));
            let delegate = Delegate {
                input: input.clone(),
                items: Vec::new(),
                selected: None,
                latency: mode.latency,
                write: mode.write,
                started: log,
            };
            let list = cx.new(|cx| ListState::new(delegate, window, cx));
            *captured.borrow_mut() = Some((input.clone(), list.clone()));
            let harness = cx.new(|_| Harness { input, list, mode });
            Root::new(harness, window, cx)
        });
        let (input, list): (Entity<InputState>, Entity<ListState<Delegate>>) =
            slot.borrow().clone().unwrap();
        let mut cx = VisualTestContext::from_window(*window.deref(), cx);
        if !mode.unfocused {
            cx.update(|window, cx| input.update(cx, |input, cx| input.focus(window, cx)));
        }
        let entered = Rc::new(std::cell::Cell::new(0));
        cx.update(|_, cx| {
            let entered = entered.clone();
            cx.subscribe(&input, move |_, event: &InputEvent, _| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    entered.set(entered.get() + 1);
                }
            })
            .detach();
        });
        // The popup subscribes to the list when it first renders.
        if mode.write == Write::OnEventFirst {
            write_on_confirm_event(&input, &list, &mut cx);
        }
        let mut fixture = Fixture {
            input: input.clone(),
            started,
            entered,
            cx,
        };
        fixture.draw();
        if mode.write == Write::OnEventLast {
            write_on_confirm_event(&input, &list, &mut fixture.cx);
        }
        fixture
    }

    fn write_on_confirm_event(
        input: &Entity<InputState>,
        list: &Entity<ListState<Delegate>>,
        cx: &mut VisualTestContext,
    ) {
        let input = input.clone();
        cx.update(|window, cx| {
            let window = window.window_handle();
            cx.subscribe(list, move |list, event: &ListEvent, cx| {
                let ListEvent::Confirm(ix) = event else {
                    return;
                };
                let Some(item) = list.read(cx).delegate().items.get(ix.row).copied() else {
                    return;
                };
                _ = window.update(cx, |_, window, cx| {
                    input.update(cx, |input, cx| input.replace_all(item, window, cx))
                });
            })
            .detach();
        });
    }

    #[gpui::test]
    fn free_text_stays_and_enter_submits_it(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        // Rows are showing, and none is highlighted until Down.
        f.typed("cpu");
        f.keys("enter");
        assert_eq!(f.value(), "cpu");
        assert_eq!(f.entered.get(), 1);

        f.typed(".nothing");
        f.keys("enter");
        assert_eq!(f.value(), "cpu.nothing");
        assert_eq!(f.entered.get(), 2);
    }

    #[gpui::test]
    fn the_keyboard_accepts_a_row_without_searching_again(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        f.typed("cpu");
        f.keys("down down enter");
        assert_eq!(f.value(), "cpu.temperature");
        assert_eq!(f.entered.get(), 0, "accepting is not submitting");

        // The popup closed, so the next Enter is the input's.
        f.keys("enter");
        assert_eq!(f.entered.get(), 1);
        assert_eq!(f.value(), "cpu.temperature");

        // Up from the first row returns to the typed text.
        f.typed("x");
        f.keys("backspace down up enter");
        assert_eq!(f.value(), "cpu.temperature");
        assert_eq!(f.entered.get(), 2);
    }

    #[cfg(feature = "test-support")]
    #[gpui::test]
    fn the_input_is_a_combo_box_that_reports_the_open_popup(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        let expanded = |f: &mut Fixture| {
            f.cx.update(|window, _| {
                let combo_boxes = gpui_base::test_support::snapshots(window)
                    .into_iter()
                    .filter(|node| node.role() == Some(gpui::Role::ComboBox))
                    .collect::<Vec<_>>();
                assert_eq!(combo_boxes.len(), 1, "{combo_boxes:?}");
                combo_boxes[0].expanded()
            })
        };
        assert_eq!(expanded(&mut f), Some(false));
        f.typed("cpu");
        assert_eq!(expanded(&mut f), Some(true));
        f.keys("escape");
        assert_eq!(expanded(&mut f), Some(false));
    }

    #[gpui::test]
    fn accepting_is_one_undoable_edit(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        f.typed("mem");
        f.keys("down enter");
        assert_eq!(f.value(), "memory.used");
        f.keys(if cfg!(target_os = "macos") {
            "cmd-z"
        } else {
            "ctrl-z"
        });
        assert_eq!(f.value(), "mem");
    }

    #[gpui::test]
    fn escape_closes_and_down_reopens(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        f.typed("mem");
        f.keys("escape enter");
        assert_eq!(f.value(), "mem");
        assert_eq!(f.entered.get(), 1);

        // Down opens with the first row highlighted.
        f.keys("down enter");
        assert_eq!(f.value(), "memory.used");
    }

    #[gpui::test]
    fn clicking_a_row_accepts_it_and_keeps_focus(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        f.typed("mem");
        f.click_first_row();
        assert_eq!(f.value(), "memory.used");
        assert!(f.input_focused());
    }

    #[gpui::test]
    fn clicking_away_closes_the_popup(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        f.typed("cpu");
        f.keys("down");
        f.cx.simulate_click(point(px(600.), px(400.)), Modifiers::default());
        f.draw();
        f.keys("enter");
        assert_eq!(f.value(), "cpu");
        assert_eq!(f.entered.get(), 1);
    }

    #[gpui::test]
    fn a_newer_query_cancels_an_older_one(cx: &mut TestAppContext) {
        let mut f = mount(
            cx,
            Mode {
                latency: Duration::from_millis(200),
                ..Mode::default()
            },
        );
        f.typed("c");
        f.wait(100);
        f.typed("p");
        f.wait(100);
        f.typed("u");
        f.wait(300);
        assert_eq!(*f.started.borrow(), ["cpu"]);

        // Async results reach the view holding the input, so the row is there.
        f.click_first_row();
        assert_eq!(f.value(), "cpu.load");
    }

    /// Accepting a row searches nothing and leaves the popup closed, wherever
    /// the value is written; typing afterwards searches again.
    fn accept_and_type_on(cx: &mut TestAppContext, write: Write, latency_ms: u64) {
        let mut f = mount(
            cx,
            Mode {
                latency: Duration::from_millis(latency_ms),
                write,
                ..Mode::default()
            },
        );
        f.typed("cpu");
        f.wait(300);
        f.started.borrow_mut().clear();
        f.keys("down enter");
        f.wait(500);
        assert_eq!(f.value(), "cpu.load");
        assert!(f.started.borrow().is_empty(), "searched after accepting");

        // The popup stayed closed, so Enter is the input's.
        f.keys("enter");
        assert_eq!(f.entered.get(), 1);
        assert_eq!(f.value(), "cpu.load");

        f.typed("x");
        f.wait(300);
        assert_eq!(*f.started.borrow(), ["cpu.loadx"]);
    }

    #[gpui::test]
    fn accepting_with_a_local_search_searches_nothing(cx: &mut TestAppContext) {
        accept_and_type_on(cx, Write::InConfirm, 0);
    }

    #[gpui::test]
    fn writing_on_the_confirm_event_heard_first(cx: &mut TestAppContext) {
        accept_and_type_on(cx, Write::OnEventFirst, 0);
    }

    #[gpui::test]
    fn writing_on_the_confirm_event_heard_last(cx: &mut TestAppContext) {
        accept_and_type_on(cx, Write::OnEventLast, 0);
    }

    #[gpui::test]
    fn writing_on_the_confirm_event_with_a_remote_search(cx: &mut TestAppContext) {
        accept_and_type_on(cx, Write::OnEventFirst, 200);
    }

    #[gpui::test]
    fn accepting_starts_no_remote_search(cx: &mut TestAppContext) {
        let mut f = mount(
            cx,
            Mode {
                latency: Duration::from_millis(200),
                ..Mode::default()
            },
        );
        f.typed("mem");
        f.wait(300);
        f.started.borrow_mut().clear();
        f.keys("down enter");
        f.wait(500);
        assert_eq!(f.value(), "memory.used");
        assert!(f.started.borrow().is_empty());
    }

    #[gpui::test]
    fn results_after_submit_do_not_open_the_popup(cx: &mut TestAppContext) {
        let mut f = mount(
            cx,
            Mode {
                latency: Duration::from_millis(200),
                ..Mode::default()
            },
        );
        f.typed("mem");
        f.keys("enter");
        assert_eq!(f.entered.get(), 1);
        f.wait(300);
        f.click_first_row();
        assert_eq!(f.value(), "mem");
    }

    #[gpui::test]
    fn the_context_menu_token_is_held_only_while_rows_show(cx: &mut TestAppContext) {
        let mut f = mount(cx, Mode::default());
        let held = |f: &mut Fixture| f.cx.update(|_, cx| GlobalState::is_in_deferred_context(cx));
        f.typed("cpu");
        assert!(held(&mut f));
        f.typed(".nothing");
        assert!(!held(&mut f));
    }

    #[gpui::test]
    fn a_change_in_code_to_an_unfocused_input_searches_nothing(cx: &mut TestAppContext) {
        let mut f = mount(
            cx,
            Mode {
                unfocused: true,
                ..Mode::default()
            },
        );
        f.input.update_in(&mut f.cx, |input, window, cx| {
            input.replace("cpu", window, cx)
        });
        f.draw();
        assert!(f.started.borrow().is_empty());
    }

    #[gpui::test]
    fn disabled_and_read_only_inputs_offer_nothing(cx: &mut TestAppContext) {
        for mode in [
            Mode {
                disabled: true,
                ..Mode::default()
            },
            Mode {
                readonly: true,
                ..Mode::default()
            },
        ] {
            let mut f = mount(cx, mode);
            f.keys("down enter");
            assert!(f.started.borrow().is_empty());
            assert_eq!(f.value(), "");
        }
    }
}
