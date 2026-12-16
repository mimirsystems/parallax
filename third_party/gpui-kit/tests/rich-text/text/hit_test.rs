#[cfg(test)]
mod tests {
    use std::ops::Range;

    use gpui::{
        AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Point,
        Render, Styled as _, TestAppContext, VisualTestContext, Window, div,
        prelude::FluentBuilder as _, px,
    };

    use crate::text::{
        CaretAffinity::{self, Downstream, Upstream},
        MarkdownNode, TextView, TextViewState,
        markdown_ext::TestInlinePlugin,
    };

    struct Root {
        state: Entity<TextViewState>,
        width: Pixels,
        selectable: bool,
        shown: bool,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let view = TextView::new(&self.state)
                .selectable(self.selectable)
                // `[@name](mention:name)` is an inline object.
                .plugin(TestInlinePlugin::new("mention").parse_with(|node, _| {
                    let markdown::mdast::Node::Link(link) = node else {
                        return None;
                    };
                    let name = link.url.strip_prefix("mention:")?;
                    Some(MarkdownNode::new("mention", ()).text(format!("@{name}")))
                }))
                // A paragraph of `$SYMBOL` is a custom block.
                .markdown_block_parser(|node, cx| {
                    let markdown::mdast::Node::Paragraph(paragraph) = node else {
                        return None;
                    };
                    let [markdown::mdast::Node::Text(text)] = paragraph.children.as_slice() else {
                        return None;
                    };
                    text.value.starts_with('$').then(|| {
                        MarkdownNode::new("ticker", ())
                            .text(text.value.clone())
                            .markdown(cx.node_source(node).unwrap_or_default())
                    })
                })
                .markdown_block_renderer("ticker", |_, _, _| div().w(px(120.)).h(px(40.)));
            div()
                .w(self.width)
                .text_size(px(16.))
                .when(self.shown, |this| this.child(view))
        }
    }

    fn setup<'a>(
        markdown: &str,
        width: Pixels,
        cx: &'a mut TestAppContext,
    ) -> (
        Entity<Root>,
        Entity<TextViewState>,
        &'a mut VisualTestContext,
    ) {
        cx.update(crate::init);
        let (root, cx) = cx.add_window_view(|_, cx| Root {
            state: cx.new(|cx| TextViewState::markdown(markdown, cx).hit_testable(true)),
            width,
            selectable: true,
            shown: true,
        });
        draw(cx);
        let state = root.read_with(cx, |root, _| root.state.clone());
        (root, state, cx)
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn hit(
        state: &Entity<TextViewState>,
        point: Point<Pixels>,
        cx: &mut VisualTestContext,
    ) -> Option<(usize, CaretAffinity, Option<Range<usize>>)> {
        state
            .read_with(cx, |state, _| state.source_offset_for_point(point))
            .map(|hit| (hit.offset(), hit.affinity(), hit.atom()))
    }

    fn caret(
        state: &Entity<TextViewState>,
        offset: usize,
        affinity: CaretAffinity,
        cx: &mut VisualTestContext,
    ) -> Option<Bounds<Pixels>> {
        state.read_with(cx, |state, _| {
            state.bounds_for_source_offset(offset, affinity)
        })
    }

    fn find(markdown: &str, needle: &str) -> Range<usize> {
        let start = markdown.find(needle).unwrap();
        start..start + needle.len()
    }

    /// Hitting a caret where it showed puts the caret back there, for every
    /// position of the source, on both sides, in every kind of block.
    #[gpui::test]
    fn a_hit_where_a_caret_showed_lands_on_it(cx: &mut TestAppContext) {
        let markdown = concat!(
            "# A **bold** title\n\n",
            "hello **world**, a [link](https://example.com) and `code` with \\*escapes\\* ",
            "&amp; entities, then enough words to wrap onto another row or two.\n\n",
            "- one\n- two [@ann](mention:ann) too\n\n",
            "| a | b |\n|---|---|\n| c | d |\n\n",
            "```rust\nlet x = 1;\nlet y = 2;\n```\n\n",
            "$TSLA\n\n",
            "a ![alt](image.png) b\n",
        );
        let (_, state, cx) = setup(markdown, px(240.), cx);
        let mut carets = 0;
        for offset in (0..=markdown.len()).filter(|ix| markdown.is_char_boundary(*ix)) {
            for affinity in [Downstream, Upstream] {
                let Some(shown) = caret(&state, offset, affinity, cx) else {
                    continue;
                };
                carets += 1;
                let at = gpui::point(shown.left(), shown.center().y);
                let (hit_offset, hit_affinity, _) = hit(&state, at, cx)
                    .unwrap_or_else(|| panic!("no hit at the caret of {offset} {affinity:?}"));
                let again = caret(&state, hit_offset, hit_affinity, cx).unwrap();
                assert!(
                    again.left() == shown.left()
                        && again.top() < shown.bottom()
                        && shown.top() < again.bottom(),
                    "{offset} {affinity:?} showed at {shown:?}, \
                     hit {hit_offset} {hit_affinity:?} shows at {again:?}",
                );
            }
        }
        assert!(carets > markdown.len(), "only {carets} carets showed");
    }

    #[gpui::test]
    fn a_hit_is_on_the_side_of_the_caret_it_is_nearest(cx: &mut TestAppContext) {
        let markdown = "hello **world**\n\nnext";
        let (_, state, cx) = setup(markdown, px(400.), cx);
        let world = find(markdown, "world");

        // Just inside the `w`, measured by the selection's own geometry.
        let w = state.read_with(cx, |state, _| {
            state.selection_adapter.text_position("hello world", 6)
        });
        assert_eq!(hit(&state, w, cx), Some((world.start, Downstream, None)));
        let shown = caret(&state, world.start, Downstream, cx).unwrap();
        assert!(
            (shown.left() - (w.x - px(1.))).abs() < px(0.01),
            "{shown:?}"
        );

        // Past the end of the line is the end of the paragraph, before the
        // closing delimiter, and stays in it.
        let end = hit(&state, gpui::point(px(390.), w.y), cx);
        assert_eq!(end, Some((world.end, Upstream, None)));

        // Source that renders nothing names the text either side of it.
        let after_world = caret(&state, world.end, Upstream, cx).unwrap();
        let next = caret(&state, markdown.find("next").unwrap(), Downstream, cx).unwrap();
        let closing = world.end + 1;
        assert_eq!(caret(&state, closing, Upstream, cx), Some(after_world));
        assert_eq!(caret(&state, closing, Downstream, cx), Some(next));

        // Outside the view there is none.
        assert_eq!(hit(&state, gpui::point(px(410.), w.y), cx), None);
    }

    #[gpui::test]
    fn a_soft_wrap_has_a_caret_on_each_row(cx: &mut TestAppContext) {
        let markdown = "alpha beta gamma delta epsilon zeta eta theta";
        let (_, state, cx) = setup(markdown, px(120.), cx);
        let wrap = (1..markdown.len())
            .find(|offset| {
                let before = caret(&state, offset - 1, Downstream, cx).unwrap();
                let after = caret(&state, *offset, Downstream, cx).unwrap();
                after.top() > before.top()
            })
            .expect("the text wraps");
        let upper = caret(&state, wrap, Upstream, cx).unwrap();
        let lower = caret(&state, wrap, Downstream, cx).unwrap();
        assert!(upper.top() < lower.top() && upper.left() > lower.left());

        let at = |caret: Bounds<Pixels>| gpui::point(caret.left(), caret.center().y);
        assert_eq!(hit(&state, at(upper), cx), Some((wrap, Upstream, None)));
        assert_eq!(hit(&state, at(lower), cx), Some((wrap, Downstream, None)));
    }

    #[gpui::test]
    fn objects_drawn_whole_are_hit_whole(cx: &mut TestAppContext) {
        let markdown = "hi [@ann](mention:ann) and ![alt](a.png) there\n\n![alt](b.png)\n\n$TSLA\n";
        let (_, state, cx) = setup(markdown, px(400.), cx);
        for atom in [
            find(markdown, "[@ann](mention:ann)"),
            find(markdown, "![alt](a.png)"),
            find(markdown, "![alt](b.png)"),
            find(markdown, "$TSLA"),
        ] {
            let start = caret(&state, atom.start, Downstream, cx)
                .unwrap_or_else(|| panic!("{atom:?} showed"));
            let end = caret(&state, atom.end, Upstream, cx).unwrap();
            assert!(start.left() < end.left(), "{atom:?}: {start:?} {end:?}");
            let left = gpui::point(start.left() + px(1.), start.center().y);
            let right = gpui::point(end.left() - px(1.), end.center().y);
            assert_eq!(
                hit(&state, left, cx),
                Some((atom.start, Downstream, Some(atom.clone())))
            );
            assert_eq!(
                hit(&state, right, cx),
                Some((atom.end, Upstream, Some(atom)))
            );
        }
    }

    #[gpui::test]
    fn only_a_painted_hit_testable_view_answers(cx: &mut TestAppContext) {
        let markdown = "hello world ![alt](a.png)";
        let (root, state, cx) = setup(markdown, px(400.), cx);
        let at = caret(&state, 3, Downstream, cx).unwrap().center();
        assert_eq!(hit(&state, at, cx), Some((3, Downstream, None)));
        let image = find(markdown, "![alt](a.png)");
        let image_at = caret(&state, image.start, Downstream, cx).unwrap().origin
            + gpui::point(px(1.), px(1.));
        assert_eq!(
            hit(&state, image_at, cx).and_then(|(_, _, atom)| atom),
            Some(image)
        );

        // A view that is not selectable keeps its text for hit testing only.
        root.update(cx, |root, cx| {
            root.selectable = false;
            cx.notify();
        });
        draw(cx);
        assert_eq!(hit(&state, at, cx), Some((3, Downstream, None)));

        // New text answers once it is painted, not from the old text's paint.
        state.update(cx, |state, cx| {
            state.set_text("other words", cx);
            assert_eq!(state.source_offset_for_point(at), None);
            assert_eq!(state.source_offset_for_point(image_at), None);
        });
        draw(cx);
        assert_eq!(hit(&state, at, cx), Some((3, Downstream, None)));

        // A view that left the window answers nothing.
        root.update(cx, |root, cx| {
            root.shown = false;
            cx.notify();
        });
        draw(cx);
        assert_eq!(hit(&state, at, cx), None);
    }
}
