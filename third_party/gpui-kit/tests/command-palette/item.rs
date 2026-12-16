#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{TestAppContext, actions, div};

    use super::*;

    actions!(command_item_test, [CloneAction]);

    #[gpui::test]
    fn cloned_entries_keep_actions_and_lazy_children_usable(cx: &mut TestAppContext) {
        let action_count = Rc::new(Cell::new(0));
        let child_count = Rc::new(Cell::new(0));
        let action_count_for_handler = action_count.clone();
        cx.update(|cx| {
            cx.on_action(move |_: &CloneAction, _| {
                action_count_for_handler.set(action_count_for_handler.get() + 1);
            });
        });

        let child_count_for_builder = child_count.clone();
        let entry = CommandEntry::Group(
            CommandGroup::new().label("Group").item(
                CommandItem::new()
                    .label("cloneable")
                    .action(Box::new(CloneAction))
                    .child(move |_, _| {
                        child_count_for_builder.set(child_count_for_builder.get() + 1);
                        div()
                    }),
            ),
        );
        let cloned = entry.clone();
        drop(entry);
        let CommandEntry::Group(group) = cloned else {
            panic!("the cloned entry should remain a group");
        };
        let cloned_item = group.items.into_iter().next().unwrap();

        let cx = cx.add_empty_window();
        cx.update(|window, cx| {
            let child = cloned_item.content.as_ref().unwrap().clone();
            _ = child(window, cx);
            window.dispatch_action(cloned_item.action.as_ref().unwrap().boxed_clone(), cx);
        });

        assert_eq!(child_count.get(), 1);
        assert_eq!(action_count.get(), 1);
    }

    #[test]
    fn label_is_optional_for_custom_content() {
        assert_eq!(CommandItem::new().label_text(), None);
        assert_eq!(
            CommandItem::new().label("Calendar").label_text(),
            Some(&"Calendar".into())
        );
    }

    #[test]
    fn matches_label_and_keywords() {
        let item = CommandItem::new()
            .label("Profile")
            .keywords(["account", "user"]);

        assert!(item.matches(""));
        assert!(item.matches("PRO"));
        assert!(item.matches("Account"));
        assert!(!item.matches("billing"));

        let unicode = CommandItem::new()
            .label("Über Settings")
            .keywords(["命令面板"]);
        assert!(unicode.matches("über"));
        assert!(unicode.matches("命令"));
        assert!(!unicode.matches("missing"));
    }
}
