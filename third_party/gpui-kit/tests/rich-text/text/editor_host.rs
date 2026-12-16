#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{
        Context, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId,
        Render, Styled as _, TestAppContext, VisualTestContext, div, rgb, rgba,
    };

    use super::*;
    use crate::text::{InlineElement, MarkdownNode, markdown_ext::TestInlinePlugin};

    type Geometries = Rc<RefCell<HashMap<u64, LeafGeometry>>>;

    /// Stands in for an editor's root element: prepaints its child inside a
    /// `collect_leaf_geometry` scope and keeps what the leaves reported.
    struct Probe {
        child: Option<AnyElement>,
        decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
        out: Geometries,
        /// Replaces `collect_leaf_geometry` with a custom sink.
        sink: Option<Rc<dyn EditorSink>>,
    }

    impl Element for Probe {
        type RequestLayoutState = AnyElement;
        type PrepaintState = ();

        fn id(&self) -> Option<ElementId> {
            None
        }

        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }

        fn request_layout(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (LayoutId, AnyElement) {
            let mut child = self.child.take().unwrap();
            (child.request_layout(window, cx), child)
        }

        fn prepaint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            child: &mut AnyElement,
            window: &mut Window,
            cx: &mut App,
        ) {
            if let Some(sink) = self.sink.take() {
                editor_seam::with_sink(sink, || child.prepaint(window, cx));
                return;
            }
            let decorations = std::mem::take(&mut self.decorations);
            let (_, geometries) = collect_leaf_geometry(decorations, || child.prepaint(window, cx));
            *self.out.borrow_mut() = geometries;
        }

        fn paint(
            &mut self,
            _: Option<&GlobalElementId>,
            _: Option<&InspectorElementId>,
            _: Bounds<Pixels>,
            child: &mut AnyElement,
            _: &mut (),
            window: &mut Window,
            cx: &mut App,
        ) {
            child.paint(window, cx);
        }
    }

    struct Host {
        blocks: Vec<BlockNode>,
        extensions: Arc<MarkdownExtensions>,
        decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
        out: Geometries,
        width: Pixels,
        sink: Option<Rc<dyn EditorSink>>,
        render_context: Option<RenderContext>,
    }

    impl Render for Host {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let rcx = self
                .render_context
                .clone()
                .unwrap_or_else(|| RenderContext::from_app(cx))
                .with_markdown_extensions(self.extensions.clone())
                .with_body_font_size(px(16.));
            let refs: Vec<&BlockNode> = self.blocks.iter().collect();
            let children: Vec<AnyElement> = refs
                .iter()
                .enumerate()
                .map(|(ix, block)| {
                    let flow = FlowPosition::at(&refs, ix, ix + 1 == refs.len());
                    block.render(ix, flow, &rcx, window, cx)
                })
                .collect();
            Probe {
                child: Some(div().w(self.width).children(children).into_any_element()),
                decorations: self.decorations.clone(),
                out: self.out.clone(),
                sink: self.sink.clone(),
            }
        }
    }

    fn draw(
        cx: &mut TestAppContext,
        blocks: Vec<BlockNode>,
        decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
        extensions: Arc<MarkdownExtensions>,
        width: Pixels,
    ) -> HashMap<u64, LeafGeometry> {
        draw_and_inspect(cx, blocks, decorations, extensions, width, |_| ()).0
    }

    fn draw_and_inspect<R>(
        cx: &mut TestAppContext,
        blocks: Vec<BlockNode>,
        decorations: HashMap<u64, Vec<(Range<usize>, Hsla)>>,
        extensions: Arc<MarkdownExtensions>,
        width: Pixels,
        inspect: impl FnOnce(&mut Window) -> R,
    ) -> (HashMap<u64, LeafGeometry>, R) {
        cx.update(crate::init);
        let out = Geometries::default();
        let (_, vcx) = cx.add_window_view({
            let out = out.clone();
            move |_, _| Host {
                blocks,
                extensions,
                decorations,
                out,
                width,
                sink: None,
                render_context: None,
            }
        });
        settle(vcx);
        let inspected = vcx.update(|window, _| inspect(window));
        (out.take(), inspected)
    }

    fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }

    fn plain(text: &str) -> Paragraph {
        let mut paragraph = Paragraph::default();
        paragraph.push(InlineNode::new(text.to_string()));
        paragraph
    }

    fn atom_plugin() -> Arc<MarkdownExtensions> {
        Arc::new(
            MarkdownExtensions::default().plugin(TestInlinePlugin::new("atom").render_with(
                |_, _, _, _| {
                    Some(InlineElement::new(div().w(px(24.)).h(px(16.))).with_baseline(px(12.)))
                },
            )),
        )
    }

    #[gpui::test]
    fn render_local_foregrounds_keep_reused_leaf_geometry(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let out = Geometries::default();
        let (host, vcx) = cx.add_window_view({
            let out = out.clone();
            move |_, cx| {
                let mut mixed = plain("a中😀").with_leaf_key(2);
                mixed.push(atom());
                mixed.push(InlineNode::new("tail"));
                Host {
                    blocks: vec![
                        BlockNode::Paragraph(plain("a中😀").with_leaf_key(1)),
                        BlockNode::Paragraph(mixed),
                    ],
                    extensions: atom_plugin(),
                    decorations: HashMap::new(),
                    out,
                    width: px(300.),
                    sink: None,
                    render_context: Some(
                        RenderContext::from_app(cx)
                            .with_foreground_ranges(1, vec![(0..8, gpui::red())])
                            .with_foreground_ranges(2, vec![(0..15, gpui::red())]),
                    ),
                }
            }
        });
        settle(vcx);
        let before = out.borrow().clone();
        for color in [Some(gpui::blue()), None] {
            host.update(vcx, |host, cx| {
                let ranges: Vec<_> = color.map(|color| (0..15, color)).into_iter().collect();
                host.render_context = Some(
                    RenderContext::from_app(cx)
                        .with_foreground_ranges(1, vec![(0..15, gpui::red())])
                        .with_foreground_ranges(1, ranges.clone())
                        .with_foreground_ranges(2, ranges.clone()),
                );
                assert_eq!(
                    host.render_context
                        .as_ref()
                        .unwrap()
                        .node
                        .foregrounds
                        .as_ref()
                        .unwrap()[&1],
                    ranges
                );
                cx.notify();
            });
            settle(vcx);
            let after = out.borrow();
            for key in [1, 2] {
                assert_eq!(after[&key].bounds(), before[&key].bounds());
                assert_eq!(after[&key].len(), before[&key].len());
                for at in [0, 1, 4, 8] {
                    assert_eq!(
                        after[&key].position_for_index(at),
                        before[&key].position_for_index(at)
                    );
                }
            }
        }
    }

    fn atom() -> InlineNode {
        InlineNode::custom(MarkdownNode::new("atom", ()).text("\u{FFFC}"))
    }

    #[gpui::test]
    fn keyed_leaves_report_geometry_and_unkeyed_leaves_do_not(cx: &mut TestAppContext) {
        let blocks = vec![
            BlockNode::Heading {
                level: 1,
                children: plain("Title").with_leaf_key(1),
                span: None,
            },
            BlockNode::Paragraph(plain("first").with_leaf_key(2)),
            BlockNode::Paragraph(plain("not an editor leaf")),
            BlockNode::CodeBlock(
                CodeBlock::new("let x = 1;".into(), Some("rust".into()), None::<Span>)
                    .with_leaf_key(3),
            ),
            BlockNode::Table(Table::new(
                vec![
                    vec![plain("a").with_leaf_key(4), plain("b").with_leaf_key(5)],
                    vec![plain("c").with_leaf_key(6), plain("d").with_leaf_key(7)],
                ],
                vec![ColumnAlign::None, ColumnAlign::Right],
            )),
            BlockNode::List {
                children: vec![BlockNode::ListItem {
                    children: vec![BlockNode::Paragraph(plain("item").with_leaf_key(8))],
                    spread: false,
                    checked: None,
                    task_marker: None,
                    span: None,
                }],
                ordered: false,
                start: None,
                span: None,
            },
        ];
        let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(300.));
        let mut keys: Vec<u64> = geometries.keys().copied().collect();
        keys.sort_unstable();
        assert_eq!(keys, (1..=8).collect::<Vec<_>>());
        for key in [1, 2, 3, 8] {
            assert!(geometries[&key].bounds().size.height > px(0.), "leaf {key}");
        }
        assert_eq!(geometries[&1].len(), "Title".len());
        assert_eq!(geometries[&3].len(), "let x = 1;".len());
        // Document order is top to bottom.
        let top = |key: u64| geometries[&key].bounds().top();
        assert!(top(1) < top(2) && top(2) < top(3) && top(3) < top(4) && top(7) < top(8));
        // Cells of one row share a line; the second column sits to the right.
        assert_eq!(top(4), top(5));
        assert!(geometries[&5].bounds().left() > geometries[&4].bounds().right() - px(1.));
    }

    #[gpui::test]
    fn wrapped_leaf_maps_indices_and_positions(cx: &mut TestAppContext) {
        let text = "the quick brown fox jumps over the lazy dog and keeps running far away";
        let blocks = vec![BlockNode::Paragraph(plain(text).with_leaf_key(1))];
        let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(120.));
        let leaf = &geometries[&1];
        assert_eq!(leaf.len(), text.len());
        assert!(!leaf.is_empty());
        let line = leaf.line_height();
        assert!(line > px(0.) && leaf.caret_height() <= line);
        let mut last_y = px(-1.);
        let mut lines = std::collections::BTreeSet::new();
        for index in 0..=text.len() {
            let caret = leaf.position_for_index(index);
            assert!(caret.y >= last_y, "carets never move up");
            last_y = caret.y;
            lines.insert((caret.y.as_f32() * 100.) as i64);
            // Hit-testing at a caret lands on that caret (at a soft wrap the
            // end of a line and the start of the next share a caret index).
            let hit = leaf.index_for_position(point(caret.x, caret.y + line / 2.));
            assert_eq!(
                leaf.position_for_index(hit),
                caret,
                "index {index} hit {hit}"
            );
        }
        assert!(lines.len() >= 3, "the text wraps onto several lines");
        // Far outside the leaf clamps to its ends.
        assert_eq!(leaf.index_for_position(point(px(-500.), px(-500.))), 0);
        assert_eq!(
            leaf.index_for_position(point(px(5000.), px(5000.))),
            text.len()
        );
    }

    /// Clicks the left and right edge of every visual line and checks the
    /// caret maps back to the clicked line (issue #3832).
    fn assert_carets_keep_their_line(leaf: &LeafGeometry) {
        let bounds = leaf.bounds();
        let line = leaf.line_height();
        let rows = (bounds.size.height / line).round() as usize;
        assert!(rows >= 3, "the text wraps onto several lines");
        let mut wraps = 0;
        for row in 0..rows {
            let row_top = bounds.top() + line * row as f32;
            let y = row_top + line / 2.;
            for x in [bounds.left() + px(1.), bounds.right() - px(1.)] {
                let caret = leaf.caret_for_position(point(x, y));
                assert_eq!(caret.index, leaf.index_for_position(point(x, y)));
                let pos = leaf.position_for_caret(caret);
                assert!(
                    (pos.y - row_top).abs() <= line / 2.,
                    "row {row} x {x:?}: {caret:?} at {pos:?}, row top {row_top:?}"
                );
                if leaf.position_for_index(caret.index).y != pos.y {
                    wraps += 1;
                }
            }
        }
        assert!(wraps > 0, "some clicks land on a soft wrap");
    }

    #[gpui::test]
    fn wrapped_whole_leaf_carets_keep_their_line(cx: &mut TestAppContext) {
        let text = "the quick brown fox jumps over the lazy dog and keeps running far away";
        let blocks = vec![BlockNode::Paragraph(plain(text).with_leaf_key(1))];
        let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(120.));
        let leaf = &geometries[&1];
        assert!(leaf.whole().is_some());
        assert_carets_keep_their_line(leaf);
        // Away from wraps both affinities agree with `position_for_index`.
        for index in [0, 1, text.len()] {
            let at = leaf.position_for_index(index);
            assert_eq!(leaf.position_for_caret(Caret::new(index)), at);
            assert_eq!(leaf.position_for_caret(Caret::upstream(index)), at);
        }
    }

    #[gpui::test]
    fn wrapped_mixed_leaf_carets_keep_their_line(cx: &mut TestAppContext) {
        let words = "the quick brown fox jumps over the lazy dog and ";
        let mut paragraph = Paragraph::default();
        paragraph.push(InlineNode::new(words));
        paragraph.push(atom());
        paragraph.push(InlineNode::new(words));
        let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
        let geometries = draw(cx, blocks, HashMap::new(), atom_plugin(), px(120.));
        let leaf = &geometries[&1];
        assert!(leaf.whole().is_none());
        assert_carets_keep_their_line(leaf);
    }

    #[gpui::test]
    fn mixed_text_and_atoms_report_boxes(cx: &mut TestAppContext) {
        let mut paragraph = Paragraph::default();
        paragraph.push(InlineNode::new("ab"));
        paragraph.push(atom());
        paragraph.push(InlineNode::new("cd"));
        let atom_len = '\u{FFFC}'.len_utf8();
        let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
        let geometries = draw(cx, blocks, HashMap::new(), atom_plugin(), px(300.));
        let leaf = &geometries[&1];
        assert_eq!(leaf.len(), 2 + atom_len + 2);
        // The box is hit-testable, and only the box.
        let range = 2..2 + atom_len;
        let before = leaf.position_for_index(2);
        let after = leaf.position_for_index(2 + atom_len);
        assert!(after.x > before.x, "the caret moves across the atom");
        let inside = point(
            (before.x + after.x) / 2.,
            before.y + leaf.line_height() / 2.,
        );
        assert_eq!(leaf.atom_at(inside), Some(range.clone()));
        assert_eq!(leaf.atom_at(point(before.x - px(8.), inside.y)), None);
        // Clicking either half of the atom puts the caret on its near edge.
        let quarter = |t: f32| point(before.x + (after.x - before.x) * t, inside.y);
        assert_eq!(leaf.index_for_position(quarter(0.25)), range.start);
        assert_eq!(leaf.index_for_position(quarter(0.75)), range.end);
        // Text on both sides keeps its own indices.
        let end = leaf.position_for_index(leaf.len());
        assert_eq!(
            leaf.index_for_position(point(end.x + px(40.), inside.y)),
            leaf.len()
        );
        assert_eq!(leaf.index_for_position(point(px(-40.), inside.y)), 0);
    }

    #[gpui::test]
    fn mixed_flow_hits_land_on_grapheme_boundaries(cx: &mut TestAppContext) {
        // Accented, CJK and emoji text (a skin-tone sequence is one grapheme
        // of two chars) on both sides of atoms, so the leaf is a mixed flow.
        let parts = ["éa", "\u{FFFC}", "中文", "\u{FFFC}", "👍🏽x"];
        let mut paragraph = Paragraph::default();
        for part in parts {
            if part == "\u{FFFC}" {
                paragraph.push(atom());
            } else {
                paragraph.push(InlineNode::new(part));
            }
        }
        let text = parts.concat();
        let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
        let geometries = draw(cx, blocks, HashMap::new(), atom_plugin(), px(400.));
        let leaf = &geometries[&1];
        assert_eq!(leaf.len(), text.len());
        let boundaries: Vec<usize> = text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain(std::iter::once(text.len()))
            .collect();

        // Sweep the whole line: every hit is a grapheme boundary that an
        // edit can use.
        let bounds = leaf.bounds();
        let y = bounds.top() + leaf.line_height() / 2.;
        let mut x = bounds.left() - px(4.);
        while x <= bounds.right() + px(4.) {
            let index = leaf.index_for_position(point(x, y));
            assert!(
                boundaries.contains(&index),
                "hit at {x:?} returned {index}, inside a grapheme of {text:?}"
            );
            let mut edited = text.clone();
            edited.insert(index, '|');
            x += px(0.5);
        }

        // The caret x of each boundary hits that boundary, never a byte
        // inside the character before it (`é`: offsets 1 and 2 share an x).
        for &index in &boundaries {
            let at = leaf.position_for_index(index);
            assert_eq!(
                leaf.index_for_position(point(at.x, y)),
                index,
                "caret position of {index} in {text:?}"
            );
        }
    }

    #[gpui::test]
    fn mixed_flow_keeps_empty_lines_and_trailing_breaks(cx: &mut TestAppContext) {
        let mut paragraph = Paragraph::default();
        paragraph.push(atom());
        paragraph.push(InlineNode::new("a\n\n"));
        let mut breaks = Paragraph::default();
        breaks.push(atom());
        breaks.push(InlineNode::new("\n\n"));
        let leaves = draw(
            cx,
            vec![
                BlockNode::Paragraph(paragraph.with_leaf_key(1)),
                BlockNode::Paragraph(breaks.with_leaf_key(2)),
            ],
            HashMap::new(),
            atom_plugin(),
            px(300.),
        );
        let leaf = &leaves[&1];
        assert_eq!(leaf.len(), 6);
        let a = leaf.position_for_index(3);
        let empty = leaf.position_for_index(5);
        let end = leaf.position_for_index(6);
        assert!(a.y < empty.y && empty.y < end.y);
        for index in [5, 6] {
            let caret = leaf.position_for_index(index);
            assert_eq!(
                leaf.index_for_position(point(
                    caret.x + px(20.),
                    caret.y + leaf.line_height() / 2.
                )),
                index
            );
        }
        assert!(leaf.bounds().bottom() >= end.y + leaf.line_height());
        let breaks = &leaves[&2];
        assert_eq!(breaks.len(), 5);
        assert!(breaks.line_height() < breaks.bounds().size.height);
        assert!(breaks.position_for_index(5).y > breaks.position_for_index(4).y);
    }

    #[gpui::test]
    fn atom_decorations_are_painted_for_custom_nodes_and_images(cx: &mut TestAppContext) {
        let color: Hsla = rgba(0x12345680).into();
        let mut custom = Paragraph::default();
        custom.push(atom());
        let mut image = Paragraph::default();
        image.push(InlineNode::image(ImageNode {
            url: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'/>".into(),
            width: Some(px(20.).into()), height: Some(px(20.).into()),
            ..Default::default()
        }));
        let blocks = vec![
            BlockNode::Paragraph(custom.with_leaf_key(1)),
            BlockNode::Paragraph(image.with_leaf_key(2)),
        ];
        let decorations = HashMap::from([
            (1, vec![(0..3, color), (1..1, color)]),
            (2, vec![(0..3, color), (3..6, color)]),
        ]);
        let (_, painted) =
            draw_and_inspect(cx, blocks, decorations, atom_plugin(), px(300.), |window| {
                let background: gpui::Background = color.into();
                window
                    .painted_quads()
                    .into_iter()
                    .filter(|quad| quad.background == background)
                    .count()
            });
        assert_eq!(
            painted, 2,
            "one overlay per atom; empty and adjacent ranges paint nothing"
        );
    }

    #[gpui::test]
    fn rekeying_cloned_leaves_preserves_each_identity(cx: &mut TestAppContext) {
        let original = plain("shared source").with_leaf_key(1);
        let copy = original.clone().with_leaf_key(2);
        let code = CodeBlock::new("let x = 1;".into(), None, None::<Span>).with_leaf_key(3);
        let copy_code = code.clone().with_leaf_key(4);
        let leaves = draw(
            cx,
            vec![
                BlockNode::Paragraph(original),
                BlockNode::Paragraph(copy),
                BlockNode::CodeBlock(code),
                BlockNode::CodeBlock(copy_code),
            ],
            HashMap::new(),
            Default::default(),
            px(300.),
        );
        assert_eq!(leaves.len(), 4);
        assert_eq!(leaves[&1].len(), "shared source".len());
        assert_eq!(leaves[&3].len(), "let x = 1;".len());
        assert!(leaves[&1].bounds().top() < leaves[&2].bounds().top());
        assert!(leaves[&3].bounds().top() < leaves[&4].bounds().top());
    }

    #[gpui::test]
    fn geometry_is_an_immutable_snapshot(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let out = Geometries::default();
        let (host, vcx) = cx.add_window_view({
            let out = out.clone();
            move |_, _| Host {
                blocks: vec![BlockNode::Paragraph(
                    plain("a long sentence that wraps when the viewport gets narrower")
                        .with_leaf_key(1),
                )],
                extensions: Default::default(),
                decorations: HashMap::new(),
                out,
                width: px(600.),
                sink: None,
                render_context: None,
            }
        });
        settle(vcx);
        let old = out.borrow()[&1].clone();
        let before = old.bounds();
        vcx.update(|_, cx| {
            host.update(cx, |host, cx| {
                host.width = px(80.);
                cx.notify();
            })
        });
        settle(vcx);
        assert!(out.borrow()[&1].bounds().size.height > before.size.height);
        assert_eq!(old.bounds(), before);
        assert_eq!(old.position_for_index(0), before.origin);
    }

    #[gpui::test]
    fn empty_keyed_leaf_has_a_line_box_and_empty_unkeyed_leaf_stays_empty(cx: &mut TestAppContext) {
        let blocks = vec![
            BlockNode::Paragraph(Paragraph::default()),
            BlockNode::Paragraph(Paragraph::default().with_leaf_key(9)),
        ];
        let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(300.));
        assert_eq!(geometries.len(), 1);
        let leaf = &geometries[&9];
        assert!(leaf.is_empty());
        assert!(leaf.bounds().size.height > px(0.));
        assert_eq!(leaf.position_for_index(0).x, leaf.bounds().left());
        assert_eq!(
            leaf.index_for_position(point(px(50.), leaf.bounds().top())),
            0
        );
    }

    #[gpui::test]
    fn image_only_leaf_reports_its_box(cx: &mut TestAppContext) {
        let image = ImageNode {
            url: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'/>".into(),
            width: Some(px(20.).into()),
            height: Some(px(20.).into()),
            ..Default::default()
        };
        let mut paragraph = Paragraph::default();
        paragraph.push(InlineNode::image(image));
        let blocks = vec![BlockNode::Paragraph(paragraph.with_leaf_key(1))];
        let geometries = draw(cx, blocks, HashMap::new(), Default::default(), px(300.));
        let leaf = &geometries[&1];
        let atom_len = '\u{FFFC}'.len_utf8();
        assert_eq!(leaf.len(), atom_len);
        let inside = leaf.bounds().center();
        assert_eq!(leaf.atom_at(inside), Some(0..atom_len));
    }

    /// Records which leaves ask for backgrounds, to prove decorations are
    /// requested for keyed leaves only.
    #[derive(Default)]
    struct Recorder {
        asked: RefCell<Vec<u64>>,
    }

    impl EditorSink for Recorder {
        fn report(&self, _: u64, _: &TextLayout) {}
        fn begin_pieces(&self, _: u64) {}
        fn report_text_piece(&self, _: u64, _: usize, _: &TextLayout) {}
        fn report_box_piece(&self, _: u64, _: Range<usize>, _: Bounds<Pixels>) {}
        fn report_empty_piece(&self, _: u64, _: usize, _: Bounds<Pixels>) {}
        fn backgrounds(&self, key: u64) -> Vec<(Range<usize>, Hsla)> {
            self.asked.borrow_mut().push(key);
            vec![(0..1, rgb(0xff0000).into())]
        }
    }

    #[gpui::test]
    fn decorations_are_requested_per_keyed_leaf(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let recorder = Rc::new(Recorder::default());
        let mut mixed = Paragraph::default();
        mixed.push(InlineNode::new("ab"));
        mixed.push(atom());
        let blocks = vec![
            BlockNode::Paragraph(plain("one").with_leaf_key(1)),
            BlockNode::Paragraph(plain("unkeyed")),
            BlockNode::Paragraph(mixed.with_leaf_key(2)),
        ];
        let (_, vcx) = cx.add_window_view({
            let sink: Rc<dyn EditorSink> = recorder.clone();
            move |_, _| Host {
                blocks,
                extensions: atom_plugin(),
                decorations: HashMap::new(),
                out: Geometries::default(),
                width: px(300.),
                sink: Some(sink),
                render_context: None,
            }
        });
        settle(vcx);
        let asked = recorder.asked.borrow();
        assert!(asked.contains(&1) && asked.contains(&2), "{asked:?}");
        assert!(asked.iter().all(|key| *key == 1 || *key == 2), "{asked:?}");
    }

    #[gpui::test]
    fn decorated_leaves_still_report_geometry(cx: &mut TestAppContext) {
        let blocks = vec![BlockNode::Paragraph(plain("hello world").with_leaf_key(1))];
        let decorations = HashMap::from([(
            1,
            vec![
                (0..5, rgba(0x3366ff80).into()),
                (6..11, rgb(0xffcc00).into()),
            ],
        )]);
        let plain_geometry = draw(
            cx,
            blocks.clone(),
            HashMap::new(),
            Default::default(),
            px(300.),
        );
        let decorated = draw(cx, blocks, decorations, Default::default(), px(300.));
        assert_eq!(
            decorated[&1].bounds().size,
            plain_geometry[&1].bounds().size,
            "decorations paint behind the text and never change layout"
        );
    }

    #[test]
    fn collect_leaf_geometry_nests_and_restores_on_panic() {
        let seen = Cell::new(0);
        let (inner_ran, geometries) = collect_leaf_geometry(HashMap::new(), || {
            assert!(editor_seam::current().is_some());
            let outer = editor_seam::current().unwrap();
            collect_leaf_geometry(HashMap::new(), || seen.set(seen.get() + 1));
            let after = editor_seam::current().unwrap();
            assert!(Rc::ptr_eq(&outer, &after), "the outer scope is restored");
            true
        });
        assert!(inner_ran && geometries.is_empty() && seen.get() == 1);
        assert!(editor_seam::current().is_none());

        let result = std::panic::catch_unwind(|| {
            collect_leaf_geometry(HashMap::new(), || panic!("boom"));
        });
        assert!(result.is_err());
        assert!(editor_seam::current().is_none(), "cleared after a panic");
    }

    #[test]
    fn parse_markdown_reads_what_an_editor_round_trips() {
        let source = "```rust title=\"x\"\nfn main() {}\n```\n\n\
                      | a | b | c | d |\n|---|:--|:-:|--:|\n| 1 | 2 | 3 | 4 |\n\n\
                      [ref]: https://example.com \"Title\"\n";
        let blocks = parse_markdown(source, Default::default()).unwrap();
        let code = blocks
            .iter()
            .find_map(|block| match block {
                BlockNode::CodeBlock(code) => Some(code),
                _ => None,
            })
            .expect("code block");
        assert_eq!(code.lang().as_deref(), Some("rust"));
        assert_eq!(code.meta().as_deref(), Some("title=\"x\""));
        let table = blocks
            .iter()
            .find_map(|block| match block {
                BlockNode::Table(table) => Some(table),
                _ => None,
            })
            .expect("table");
        assert_eq!(
            table.column_aligns(),
            [
                ColumnAlign::None,
                ColumnAlign::Left,
                ColumnAlign::Center,
                ColumnAlign::Right
            ]
        );
        let cells: Vec<Vec<String>> = table
            .rows()
            .map(|row| {
                row.map(|cell| cell.children().iter().map(|c| c.text()).collect())
                    .collect()
            })
            .collect();
        assert_eq!(cells, [["a", "b", "c", "d"], ["1", "2", "3", "4"]]);
        assert!(blocks.iter().any(|block| matches!(
            block,
            BlockNode::Definition { identifier, .. } if identifier.as_ref() == "ref"
        )));
        assert!(
            blocks
                .iter()
                .all(|block| block.span().is_some() || matches!(block, BlockNode::Unknown))
        );
    }

    #[test]
    fn parse_markdown_matches_text_view_parse() {
        let source = "# Title\n\nSome **bold** and `code` and ==mark==.\n\n- one\n- two\n";
        let mut cx = NodeContext::default();
        let expected = markdown::parse(source, &mut cx).unwrap();
        let blocks = parse_markdown(source, Default::default()).unwrap();
        assert_eq!(blocks, *expected.blocks);
    }

    #[test]
    fn table_and_paragraph_builders_read_back() {
        let mut paragraph = Paragraph::default();
        paragraph.push(InlineNode::new("hi").marks(vec![(0..2, TextMark::default().bold())]));
        assert_eq!(paragraph.children()[0].text(), "hi");
        assert!(paragraph.children()[0].mark_runs()[0].1.bold);
        assert!(paragraph.children()[0].as_image().is_none());
        assert!(paragraph.children()[0].as_custom().is_none());
        let table = Table::new(vec![vec![paragraph]], vec![ColumnAlign::Center]);
        assert_eq!(table.rows().count(), 1);
        assert_eq!(table.column_aligns(), [ColumnAlign::Center]);
    }
}
