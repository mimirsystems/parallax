#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::PopupMenuItem;
    use gpui::{AppContext as _, MouseButton, Render, TestAppContext, point, px};
    use std::cell::RefCell;

    /// A tree whose rows' menu holds a submenu, noting each row whose
    /// submenu item ran.
    struct TreeRoot {
        tree: Entity<TreeState>,
        ran: Rc<RefCell<Vec<gpui::SharedString>>>,
    }

    impl Render for TreeRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let ran = self.ran.clone();
            div().size_full().child(
                tree(&self.tree, |ix, entry, _, _, _| {
                    ListItem::new(ix)
                        .h(px(24.))
                        .child(entry.item().label.clone())
                })
                .context_menu(move |_, entry, menu, window, cx| {
                    let (ran, id) = (ran.clone(), entry.item().id.clone());
                    menu.submenu("Copy", window, cx, move |menu, _, _| {
                        let (ran, id) = (ran.clone(), id.clone());
                        menu.item(
                            PopupMenuItem::new("Name")
                                .on_click(move |_, _, _| ran.borrow_mut().push(id.clone())),
                        )
                    })
                }),
            )
        }
    }

    #[gpui::test]
    fn a_rows_menu_holds_a_submenu(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let ran = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let ran = ran.clone();
            move |_, cx| {
                let items = vec![TreeItem::new("a", "a"), TreeItem::new("b", "b")];
                let tree = cx.new(|cx| TreeState::new(cx).items(items));
                TreeRoot { tree, ran }
            }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });

        // Right-click the second row, then go into its submenu and run it.
        let press = point(px(10.), px(36.));
        cx.simulate_mouse_down(press, MouseButton::Right, Default::default());
        cx.simulate_mouse_up(press, MouseButton::Right, Default::default());
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("down right");
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(ran.borrow().as_slice(), ["b"]);
    }

    #[gpui::test]
    fn shift_f10_opens_the_selected_rows_menu(cx: &mut TestAppContext) {
        cx.update(|cx| crate::init(cx));
        let ran = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let ran = ran.clone();
            move |window, cx| {
                let items = vec![TreeItem::new("a", "a"), TreeItem::new("b", "b")];
                let tree = cx.new(|cx| TreeState::new(cx).items(items));
                tree.update(cx, |tree, cx| {
                    tree.set_selected_index(Some(1), cx);
                    tree.focus(window, cx);
                });
                TreeRoot { tree, ran }
            }
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });

        cx.simulate_keystrokes("shift-f10");
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("down right");
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(ran.borrow().as_slice(), ["b"]);
    }

    #[test]
    fn legacy_tree_types_are_base_types() {
        fn accepts_base(_: gpui_base::TreeItem) {}
        accepts_base(TreeItem::new("id", "Label"));
    }
}
