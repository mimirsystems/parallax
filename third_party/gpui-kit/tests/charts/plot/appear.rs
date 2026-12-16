#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc, time::Duration};

    use gpui::{
        Bounds, Context, ElementId, IntoElement, ParentElement as _, Pixels, Render, Styled as _,
        TestAppContext, WindowHandle, px, size,
    };

    use super::*;
    use crate::{
        PlotMotion, PlotTheme,
        motion::Transition,
        plot::{Plot, PlotElement},
    };

    /// A plot that records the appear progress it is handed each frame.
    struct Recorder {
        samples: Rc<RefCell<Vec<f32>>>,
        generation: Option<u64>,
    }

    impl IntoElement for Recorder {
        type Element = PlotElement<Self>;

        fn into_element(self) -> Self::Element {
            PlotElement::new(self)
        }
    }

    impl Plot for Recorder {
        fn paint(&mut self, _: Bounds<Pixels>, _: &mut Window, _: &mut App) {}

        fn id(&self) -> Option<ElementId> {
            Some("recorder".into())
        }

        // Appear motion rides on the id alone, without the interactive layer.
        fn interactive(&self) -> bool {
            false
        }

        fn appear(&mut self, appear: PlotAppear, _: &mut Window, _: &mut App) {
            self.samples.borrow_mut().push(appear.progress());
        }

        fn appear_generation(&self) -> Option<u64> {
            self.generation
        }
    }

    struct RecorderView {
        samples: Rc<RefCell<Vec<f32>>>,
        generation: Option<u64>,
    }

    impl Render for RecorderView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Recorder {
                samples: self.samples.clone(),
                generation: self.generation,
            }
        }
    }

    /// A recorder that can be taken out of the tree and put back, inside a
    /// [`PlotAppearScope`] named `scope` or none.
    struct ScopedView {
        samples: Rc<RefCell<Vec<f32>>>,
        scope: Option<usize>,
        mounted: bool,
        generation: u64,
    }

    impl Render for ScopedView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let plot = self.mounted.then(|| Recorder {
                samples: self.samples.clone(),
                generation: Some(self.generation),
            });
            let body = gpui::div().size_full().children(plot);
            match self.scope {
                Some(scope) => PlotAppearScope::new(("scope", scope), body).into_any_element(),
                None => body.into_any_element(),
            }
        }
    }

    fn set_theme(cx: &mut TestAppContext) {
        cx.update(|cx| {
            cx.set_global(Theme::default());
            Theme::global_mut(cx).plot = PlotTheme::new().with_motion(
                PlotMotion::default()
                    .with_appear(Transition::new(Duration::from_millis(100)).ease(|t| t)),
            );
        });
    }

    fn open_scoped(
        cx: &mut TestAppContext,
        scope: Option<usize>,
    ) -> (WindowHandle<ScopedView>, Rc<RefCell<Vec<f32>>>) {
        set_theme(cx);
        let samples = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let samples = samples.clone();
            move |_, _| ScopedView {
                samples,
                scope,
                mounted: true,
                generation: 0,
            }
        });
        cx.run_until_parked();
        (window, samples)
    }

    /// Change the view, then return the progress the plot was handed on the
    /// frame that follows, if it was painted.
    fn update_scoped(
        window: WindowHandle<ScopedView>,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut ScopedView),
    ) -> Option<f32> {
        window
            .update(cx, |view, _, cx| {
                f(view);
                view.samples.borrow_mut().clear();
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |view, _, _| view.samples.borrow().last().copied())
            .unwrap()
    }

    fn finish_appear(window: WindowHandle<ScopedView>, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_millis(100));
        window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn open(
        cx: &mut TestAppContext,
        generation: Option<u64>,
    ) -> (WindowHandle<RecorderView>, Rc<RefCell<Vec<f32>>>) {
        set_theme(cx);
        let samples = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let samples = samples.clone();
            move |_, _| RecorderView {
                samples,
                generation,
            }
        });
        cx.run_until_parked();
        (window, samples)
    }

    fn next_frame(window: WindowHandle<RecorderView>, cx: &mut TestAppContext) -> usize {
        let frames = window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap();
        cx.run_until_parked();
        frames
    }

    #[gpui::test]
    fn test_plot_appears_once_over_the_theme_duration(cx: &mut TestAppContext) {
        let (window, samples) = open(cx, Some(0));
        assert_eq!(samples.borrow().last(), Some(&0.));

        cx.executor().advance_clock(Duration::from_millis(50));
        next_frame(window, cx);
        assert_eq!(samples.borrow().last(), Some(&0.5));

        cx.executor().advance_clock(Duration::from_millis(50));
        next_frame(window, cx);
        assert_eq!(samples.borrow().last(), Some(&1.));

        // Once whole, the plot stops asking for frames and stays whole.
        assert_eq!(next_frame(window, cx), 0);
        window.update(cx, |_, window, _| window.refresh()).unwrap();
        cx.run_until_parked();
        assert_eq!(samples.borrow().last(), Some(&1.));
    }

    #[gpui::test]
    fn test_reduced_motion_skips_the_appear(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (window, samples) = open(cx, Some(0));
        assert_eq!(samples.borrow().first(), Some(&1.));
        assert_eq!(next_frame(window, cx), 0);
    }

    /// A plot that does not opt in is whole at once and asks for no frames,
    /// even with an appear duration in the theme.
    #[gpui::test]
    fn test_plot_without_a_generation_does_not_appear(cx: &mut TestAppContext) {
        let (window, samples) = open(cx, None);
        assert_eq!(samples.borrow().first(), Some(&1.));
        assert_eq!(next_frame(window, cx), 0);
    }

    /// A new generation starts the appear over.
    #[gpui::test]
    fn test_new_generation_replays_the_appear(cx: &mut TestAppContext) {
        let (window, samples) = open(cx, Some(0));
        cx.executor().advance_clock(Duration::from_millis(100));
        next_frame(window, cx);
        assert_eq!(samples.borrow().last(), Some(&1.));

        window
            .update(cx, |view, _, cx| {
                view.generation = Some(1);
                cx.notify();
            })
            .unwrap();
        cx.run_until_parked();
        assert_eq!(samples.borrow().last(), Some(&0.));
    }

    /// Inside a scope, a plot painted again after a gap is whole at once and
    /// asks for no frames.
    #[gpui::test]
    fn test_scope_keeps_a_finished_appear_across_a_remount(cx: &mut TestAppContext) {
        let (window, samples) = open_scoped(cx, Some(0));
        assert_eq!(samples.borrow().last(), Some(&0.));
        finish_appear(window, cx);
        assert_eq!(samples.borrow().last(), Some(&1.));

        assert_eq!(update_scoped(window, cx, |view| view.mounted = false), None);
        assert_eq!(
            update_scoped(window, cx, |view| view.mounted = true),
            Some(1.)
        );
        let frames = window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap();
        assert_eq!(frames, 0);

        // A new generation still replays.
        assert_eq!(
            update_scoped(window, cx, |view| view.generation = 1),
            Some(0.)
        );
    }

    /// A plot taken away before its appear finished draws in again.
    #[gpui::test]
    fn test_scope_replays_an_unfinished_appear(cx: &mut TestAppContext) {
        let (window, _) = open_scoped(cx, Some(0));
        assert_eq!(update_scoped(window, cx, |view| view.mounted = false), None);
        assert_eq!(
            update_scoped(window, cx, |view| view.mounted = true),
            Some(0.)
        );
    }

    /// The memory goes with the scope: a scope under a new id, or one that
    /// stops being painted, draws its plots in afresh.
    #[gpui::test]
    fn test_scope_forgets_when_it_goes(cx: &mut TestAppContext) {
        let (window, _) = open_scoped(cx, Some(0));
        finish_appear(window, cx);
        assert_eq!(
            update_scoped(window, cx, |view| view.scope = Some(1)),
            Some(0.)
        );

        finish_appear(window, cx);
        assert_eq!(
            update_scoped(window, cx, |view| view.scope = None),
            Some(0.)
        );
        finish_appear(window, cx);
        assert_eq!(
            update_scoped(window, cx, |view| view.scope = Some(1)),
            Some(0.)
        );
    }

    /// Without a scope, a plot painted again after a gap draws in again.
    #[gpui::test]
    fn test_without_a_scope_a_remount_replays(cx: &mut TestAppContext) {
        let (window, _) = open_scoped(cx, None);
        finish_appear(window, cx);
        assert_eq!(update_scoped(window, cx, |view| view.mounted = false), None);
        assert_eq!(
            update_scoped(window, cx, |view| view.mounted = true),
            Some(0.)
        );
    }

    fn at(time: f32) -> PlotAppear {
        PlotAppear {
            time,
            easing: Easing::Linear,
        }
    }

    #[test]
    fn test_complete_appear() {
        let appear = PlotAppear::complete();
        assert!(!appear.is_appearing());
        assert_eq!(appear.progress(), 1.);
        assert_eq!(appear.staggered(3, 10, 0.5), 1.);
    }

    #[test]
    fn test_staggered_marks_share_the_appear() {
        // The first mark starts at once, the last once the spread has passed.
        assert_eq!(at(0.).staggered(0, 5, 0.5), 0.);
        assert_eq!(at(0.25).staggered(0, 5, 0.5), 0.5);
        assert_eq!(at(0.5).staggered(4, 5, 0.5), 0.);
        assert_eq!(at(0.75).staggered(4, 5, 0.5), 0.5);
        // Every mark finishes with the appear.
        for index in 0..5 {
            assert_eq!(at(1.).staggered(index, 5, 0.5), 1.);
        }
    }

    #[test]
    fn test_staggered_without_spread_moves_together() {
        assert_eq!(at(0.4).staggered(0, 3, 0.), 0.4);
        assert_eq!(at(0.4).staggered(2, 3, 0.), 0.4);
        // A lone mark ignores the spread.
        assert_eq!(at(0.4).staggered(0, 1, 0.5), 0.4);
    }
}
