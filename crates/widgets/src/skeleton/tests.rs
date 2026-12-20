//! Skeleton rows: gpui-kit's pulse and flutter_animate's shimmer as a table, the shapes, screen readers (hidden
//! shapes, a busy group), reduced motion and the styling contract.

use std::{rc::Rc, time::Duration};

use gpui::{
    AnyElement, Context, Render, TestAppContext, VisualTestContext, accesskit::Role as A11yRole,
    px, size,
};
use parallax_motion::curves::Linear;

use super::*;
use crate::{
    animate::Cycle,
    test_support::{endless_frame, init_with_theme, redraw_with_sheet},
};

type Build = Rc<dyn Fn() -> AnyElement>;

struct Host(Build);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child((self.0)())
    }
}

fn harness(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(init_with_theme);
    let build: Build = Rc::new(build);
    let (_, cx) = cx.add_window_view(move |_, _| Host(build.clone()));
    cx.simulate_resize(size(px(400.), px(300.)));
    cx.simulate_a11y_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(selector).expect(selector)
}

/// gpui-kit's pulse (`1 - delta * 0.5`) and the shimmer band crossing the bone: (name, effect, phase, look).
#[test]
fn each_effect_looks_as_its_source() {
    let rows = [
        (
            "pulse at rest",
            SkeletonEffect::Pulse,
            Some(0.),
            Look::Pulse { opacity: 1. },
        ),
        (
            "pulse at its dimmest",
            SkeletonEffect::Pulse,
            Some(1.),
            Look::Pulse { opacity: 0.5 },
        ),
        (
            "shimmer enters from the start",
            SkeletonEffect::Shimmer,
            Some(0.),
            Look::Shimmer { band_left: -BAND },
        ),
        (
            "shimmer leaves at the end",
            SkeletonEffect::Shimmer,
            Some(1.),
            Look::Shimmer { band_left: 1. },
        ),
        (
            "reduced motion: still",
            SkeletonEffect::Shimmer,
            None,
            Look::Still,
        ),
    ];
    for (name, effect, phase, expected) in rows {
        assert_eq!(look(effect, phase, &Linear), expected, "{name}");
    }
}

/// Shapes: a rect is one full bone, text is lines with a shorter last one, a circle one round bone.
#[gpui::test]
fn shapes_lay_out_their_bones(cx: &mut TestAppContext) {
    assert_eq!(bones(SkeletonShape::Text { lines: 3 }), vec![1., 1., 0.6]);
    assert_eq!(bones(SkeletonShape::Text { lines: 1 }), vec![1.]);
    let cx = harness(cx, || {
        div()
            .flex()
            .flex_col()
            .child(Skeleton::new("lines").shape(SkeletonShape::Text { lines: 2 }))
            .into_any_element()
    });
    let (first, last) = (bounds(cx, "skeleton-bone-0"), bounds(cx, "skeleton-bone-1"));
    assert_eq!(first.size.width, px(200.));
    assert_eq!(last.size.width, px(120.), "the last line is shorter");
    assert!(last.top() > first.bottom(), "lines stack with a gap");
}

/// Screen readers: the shapes are hidden; the group around them is a busy group with its label.
#[gpui::test]
fn skeletons_are_hidden_inside_a_busy_group(cx: &mut TestAppContext) {
    let cx = harness(cx, || {
        SkeletonGroup::new("card")
            .accessibility_label("Loading profile")
            .child(Skeleton::new("avatar").shape(SkeletonShape::Circle))
            .child(Skeleton::new("text").shape(SkeletonShape::Text { lines: 2 }))
            .into_any_element()
    });
    let nodes = cx.a11y_tree_updates().pop().expect("a tree update").nodes;
    let (_, group) = nodes
        .iter()
        .find(|(_, node)| node.role() == A11yRole::Group)
        .expect("the group");
    assert_eq!(group.label(), Some("Loading profile"));
    assert!(group.is_busy());
    assert!(
        nodes.iter().all(|(_, node)| node.role() == A11yRole::Group
            || node.role() == A11yRole::Window
            || node.is_hidden()),
        "the shapes are hidden: {nodes:?}"
    );
}

/// An animating skeleton paints at each present without asking for a frame, so its view is not rendered again
/// (patch 0132); under reduced motion it is still and does neither.
#[gpui::test]
#[ignore = "patch 0132 regression since the b3503fc sync: a paint animation renders its view every frame (docs/upstream-notes.md)"]
fn reduced_motion_skeleton_is_still(cx: &mut TestAppContext) {
    for effect in [SkeletonEffect::Pulse, SkeletonEffect::Shimmer] {
        for (reduce, paints) in [(false, true), (true, false)] {
            let cx = harness(cx, move || {
                Skeleton::new("bone").effect(effect).into_any_element()
            });
            cx.update(|_, cx| cx.set_reduce_motion(reduce));
            endless_frame(cx);
            let (asked, painted) = endless_frame(cx);
            assert_eq!(
                (asked, painted > 0),
                (0, paints),
                "{effect:?}, reduced {reduce}"
            );
        }
    }
}

/// The styling contract: (a) root style, (b) a bone part style, (c) the busy state's style (a skeleton is always
/// busy), (d) a slower cycle leaves the shimmer band further back.
#[gpui::test]
fn root_part_and_motion_overrides_take_effect(cx: &mut TestAppContext) {
    let cx = harness(cx, || {
        Skeleton::new("styled")
            .w(px(100.))
            .part(SkeletonPart::Bone, |s| s.h(px(20.)))
            .part_state(SkeletonPart::Bone, State::Busy, |s| s.min_h(px(24.)))
            .into_any_element()
    });
    let bone = bounds(cx, "skeleton-bone-0");
    assert_eq!(bone.size.width, px(100.), "root style");
    assert_eq!(bone.size.height, px(24.), "part, then busy state");

    // The band is painted, not laid out: its place 480 ms in, from the motion as the skeleton reads it.
    let tokens = cx.update(|_, cx| cx.theme().feedback.skeleton);
    let start = web_time::Instant::now();
    let mut lefts = Vec::new();
    for period in [Duration::from_millis(1000), Duration::from_secs(10)] {
        let motion = SkeletonMotion::from_theme(&tokens).cycle(period, Linear);
        let cycle = Cycle {
            start,
            period: motion.cycle.duration,
            reverse: false,
        };
        let phase = cycle.phase(start + Duration::from_millis(480));
        if let Look::Shimmer { band_left } = look(
            SkeletonEffect::Shimmer,
            Some(phase),
            motion.cycle.curve.as_ref(),
        ) {
            lefts.push(band_left);
        }
    }
    assert!(
        lefts.len() == 2 && lefts[1] < lefts[0],
        "a slower sweep is further back: {lefts:?}"
    );
}

/// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.skeleton` takes effect, and the app's own row
/// beats it. (name, the app's row, the bone's height)
#[gpui::test]
fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", false, px(20.)),
        ("the app's row beats it", true, px(30.)),
    ];
    for (name, own, height) in rows {
        let cx = harness(cx, move || {
            Skeleton::new("styled")
                .w(px(100.))
                .when(own, |s| s.part(SkeletonPart::Bone, |s| s.h(px(30.))))
                .into_any_element()
        });
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            skeleton: s.skeleton.part(SkeletonPart::Bone, |s| s.h(px(20.))),
            ..s
        });
        assert_eq!(bounds(cx, "skeleton-bone-0").size.height, height, "{name}");
    }
}
