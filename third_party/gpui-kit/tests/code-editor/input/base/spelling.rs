#[cfg(test)]
mod tests {
    use std::{cell::RefCell, ops::Range, rc::Rc};

    use gpui::{App, SharedString};

    use super::{CorrectSpelling, LearnSpelling, SpellChecker};
    use crate::input::TextareaState;

    /// Knows the words it was given and those it learned; guesses "world"
    /// for anything else.
    struct Words(Rc<RefCell<Vec<String>>>);

    impl SpellChecker for Words {
        fn misspelled_words(&self, text: &str, _: &App) -> Vec<Range<usize>> {
            let known = self.0.borrow();
            let mut found = Vec::new();
            let mut start = 0;
            for word in text.split(' ') {
                if !word.is_empty() && !known.iter().any(|k| k == word) {
                    found.push(start..start + word.len());
                }
                start += word.len() + 1;
            }
            found
        }

        fn guesses(&self, _: &str, _: &App) -> Vec<SharedString> {
            vec!["world".into()]
        }

        fn learn(&self, word: &str, _: &mut App) {
            self.0.borrow_mut().push(word.to_owned());
        }
    }

    #[gpui::test]
    fn misspelled_words_are_found_corrected_and_learned(cx: &mut gpui::TestAppContext) {
        cx.update(crate::init);
        let known = Rc::new(RefCell::new(vec!["hello".to_owned(), "world".to_owned()]));
        let checker = Words(known.clone());
        let (state, cx) = cx.add_window_view(|window, cx| {
            TextareaState::new(window, cx)
                .spell_checker(checker)
                .default_value("hello wurld zorp")
        });
        let misspelled = |cx: &mut gpui::VisualTestContext| {
            state.read_with(cx, |state, cx| state.misspelled_words(cx).to_vec())
        };
        assert_eq!(misspelled(cx), vec![6..11, 12..16]);

        // A word is not marked while it is being typed at its end.
        cx.update(|_, cx| state.update(cx, |state, cx| state.set_selected_range(16..16, cx)));
        let shown = state.read_with(cx, |state, cx| state.misspellings_shown(cx));
        assert_eq!(shown, vec![6..11]);

        let found = state.read_with(cx, |state, cx| state.misspelling_at(8, cx));
        assert_eq!(
            found.map(|m| (m.word, m.guesses)),
            Some(("wurld".into(), vec!["world".into()]))
        );

        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_selected_range(8..8, cx);
                let world = CorrectSpelling {
                    replacement: "world".into(),
                };
                state.correct_spelling(&world, window, cx);
            })
        });
        assert_eq!(
            state.read_with(cx, |state, _| state.value()),
            "hello world zorp"
        );
        assert_eq!(misspelled(cx), vec![12..16]);

        cx.update(|window, cx| {
            state.update(cx, |state, cx| {
                state.set_selected_range(13..13, cx);
                state.learn_spelling(&LearnSpelling, window, cx);
            })
        });
        assert!(known.borrow().iter().any(|k| k == "zorp"));
        assert!(misspelled(cx).is_empty());
    }
}
