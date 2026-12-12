//! Floating toolbar: the toolbar node and its arrow keys, Compose's collapse into the FAB, and the styling contract.

use a11y_table::Tree;
use gpui::{
    AppContext as _, Context, Render, TestAppContext, VisualTestContext, accesskit::Role as AxRole,
};

use super::*;
use crate::{
    ButtonVariant,
    button::tests::press,
    tabs::tests::settle,
    test_support::{init_with_theme, redraw_with_sheet},
};

/// How a row sets the toolbar up.
struct Harness {
    axis: Axis,
    expansion: Expansion,
    fab: bool,
    sheet: StyleSheet<FloatingToolbarPart>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut toolbar = FloatingToolbar::new("t")
            .accessibility_label("Edit")
            .axis(self.axis)
            .expansion(self.expansion)
            .buttons(["Bold", "Italic", "Underline"].map(|label| {
                Button::new(label)
                    .accessibility_id(label)
                    .accessibility_label(label)
                    .variant(ButtonVariant::Ghost)
                    .icon(div().child("•"))
            }))
            .when(self.fab, |t| {
                t.fab(
                    Button::new("fab")
                        .variant(ButtonVariant::Fab)
                        .icon(div().child("+")),
                )
            });
        toolbar.parts = toolbar.parts.then(&self.sheet);
        div().size_full().child(toolbar)
    }
}

/// Opens `harness` in a window, returning the view so a row can change it afterwards.
fn open(
    cx: &mut TestAppContext,
    harness: Harness,
) -> (&mut VisualTestContext, gpui::Entity<Harness>) {
    cx.update(|cx| {
        init_with_theme(cx);
        cx.set_reduce_motion(true);
    });
    let view = cx.new(|_| harness);
    let (_, cx) = cx.add_window_view({
        let view = view.clone();
        move |_, _| Wrap(view)
    });
    cx.simulate_resize(gpui::size(px(600.), px(400.)));
    cx.simulate_a11y_activation();
    settle(cx);
    (cx, view)
}

struct Wrap(gpui::Entity<Harness>);

impl Render for Wrap {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

fn harness(axis: Axis, expansion: Expansion, fab: bool) -> Harness {
    Harness {
        axis,
        expansion,
        fab,
        sheet: StyleSheet::default(),
    }
}

/// A named toolbar holding the buttons.
#[gpui::test]
fn the_tree_is_a_toolbar(cx: &mut TestAppContext) {
    let (cx, _) = open(cx, harness(Axis::Horizontal, Expansion::Expanded, true));
    let tree = Tree::last(cx);
    let toolbar = tree.node("t");
    assert_eq!(toolbar.role(), AxRole::Toolbar);
    assert_eq!(toolbar.label(), Some("Edit"));
    assert_eq!(tree.node("Italic").role(), AxRole::Button);
}

/// APG toolbar keys along the axis: (name, axis, keys after Tab enters, focused).
#[gpui::test]
fn arrows_along_the_axis_move_focus(cx: &mut TestAppContext) {
    let rows: [(&str, Axis, &[&str], &str); 5] = [
        ("tab enters on the first", Axis::Horizontal, &[], "Bold"),
        ("right moves on", Axis::Horizontal, &["right"], "Italic"),
        ("a row ignores down", Axis::Horizontal, &["down"], "Bold"),
        ("a column moves down", Axis::Vertical, &["down"], "Italic"),
        ("end", Axis::Horizontal, &["end"], "Underline"),
    ];
    for (name, axis, keys, focused) in rows {
        let (cx, _) = open(cx, harness(axis, Expansion::Expanded, false));
        cx.update(|window, cx| window.focus_next(cx));
        settle(cx);
        for key in keys {
            press(cx, key);
        }
        settle(cx);
        assert_eq!(Tree::last(cx).focused(), Some(focused), "{name}");
    }
}

/// Compose's collapse: with a FAB the toolbar folds away and the FAB grows from 56 to 80; without one it stays;
/// expanding again brings the toolbar back at its full size. Each row opens expanded, then takes its steps.
/// (name, axis, steps, FAB, toolbar shows, FAB side)
#[gpui::test]
fn collapsing_folds_the_toolbar_into_the_fab(cx: &mut TestAppContext) {
    type Row = (
        &'static str,
        Axis,
        &'static [Expansion],
        bool,
        bool,
        Option<Pixels>,
    );
    let rows: [Row; 5] = [
        ("expanded", Axis::Horizontal, &[], true, true, Some(px(56.))),
        (
            "collapsed",
            Axis::Horizontal,
            &[Expansion::Collapsed],
            true,
            false,
            Some(px(80.)),
        ),
        (
            "collapsed, vertical",
            Axis::Vertical,
            &[Expansion::Collapsed],
            true,
            false,
            Some(px(80.)),
        ),
        (
            "expanded again: the toolbar back at full size",
            Axis::Horizontal,
            &[Expansion::Collapsed, Expansion::Expanded],
            true,
            true,
            Some(px(56.)),
        ),
        (
            "no FAB: nothing to collapse into",
            Axis::Horizontal,
            &[Expansion::Collapsed],
            false,
            true,
            None,
        ),
    ];
    for (name, axis, steps, fab, shows, side) in rows {
        let (cx, view) = open(cx, harness(axis, Expansion::Expanded, fab));
        let extent = |cx: &mut VisualTestContext| {
            cx.debug_bounds("floating-toolbar-content")
                .expect("content")
                .size
                .along(axis)
        };
        let full = extent(cx);
        for &expansion in steps {
            view.update(cx, |h, cx| {
                h.expansion = expansion;
                cx.notify();
            });
            settle(cx);
        }
        let expected = match shows {
            true => full,
            false => px(0.),
        };
        assert_eq!(extent(cx), expected, "{name}: toolbar");
        assert_eq!(
            cx.debug_bounds("floating-toolbar-fab")
                .map(|b| b.size.width),
            side,
            "{name}: FAB"
        );
        if !shows && fab {
            let content = cx
                .debug_bounds("floating-toolbar-content")
                .expect("content");
            let fab = cx.debug_bounds("floating-toolbar-fab").expect("FAB");
            let (content, fab) = (content.origin, fab.origin);
            match axis {
                Axis::Horizontal => assert_eq!(fab.x, content.x, "{name}: no gap before the FAB"),
                Axis::Vertical => assert_eq!(fab.y, content.y, "{name}: no gap before the FAB"),
            }
        }
    }
}

/// The styling contract: a theme sheet row on the FAB box, and the app's row beating it. (name, app row, FAB side)
#[gpui::test]
fn sheet_and_app_rows_take_effect(cx: &mut TestAppContext) {
    let rows = [
        ("the sheet's row", false, px(60.)),
        ("the app's row beats it", true, px(70.)),
    ];
    for (name, own, side) in rows {
        let sheet = match own {
            true => StyleSheet::default().part(FloatingToolbarPart::Fab, |s| s.size(px(70.))),
            false => StyleSheet::default(),
        };
        let (cx, _) = open(
            cx,
            Harness {
                sheet,
                ..harness(Axis::Horizontal, Expansion::Expanded, true)
            },
        );
        redraw_with_sheet(cx, |s| crate::ThemeStyles {
            floating_toolbar: s
                .floating_toolbar
                .part(FloatingToolbarPart::Fab, |s| s.size(px(60.))),
            ..s
        });
        assert_eq!(
            cx.debug_bounds("floating-toolbar-fab")
                .map(|b| b.size.width),
            Some(side),
            "{name}"
        );
    }
}
