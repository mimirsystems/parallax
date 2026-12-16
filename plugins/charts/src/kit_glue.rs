//! What GPUI Kit's plot and chart code takes from its component and base crates, mapped to Parallax's: one module, so
//! the ported files stay as GPUI Kit wrote them and a fix there diffs in. Motion is `parallax-motion`'s `Motion`,
//! sizes and colours are the theme's.

use std::{rc::Rc, sync::Arc};

use parallax::gpui::{
    App, Deferred, Div, ElementId, FontWeight, Hsla, Pixels, Rgba, SharedString, Styled, Window,
    div, px,
};
use parallax::motion::{Curve, Curves, Motion, Spring, Timing, Transition};

/// A motion's key: an element id, or one with a name under it (GPUI Kit's `TransitionId`).
pub struct TransitionId(ElementId);

impl From<ElementId> for TransitionId {
    fn from(id: ElementId) -> Self {
        TransitionId(id)
    }
}

impl From<&'static str> for TransitionId {
    fn from(name: &'static str) -> Self {
        TransitionId(ElementId::from(name))
    }
}

impl<A: Into<ElementId>, B: Into<SharedString>> From<(A, B)> for TransitionId {
    fn from((id, name): (A, B)) -> Self {
        TransitionId(ElementId::NamedChild(Arc::new(id.into()), name.into()))
    }
}

/// How a pointer glides: the spring, and whether it travels from where it is (`false` snaps to the target).
#[derive(Clone, Copy)]
pub struct Glide {
    spring: Spring,
    travel: bool,
}

impl Glide {
    /// Whether the value travels to a new target; `false` jumps.
    pub(crate) fn with_travel(mut self, travel: bool) -> Self {
        self.travel = travel;
        self
    }
}

impl From<Spring> for Glide {
    fn from(spring: Spring) -> Self {
        Glide {
            spring,
            travel: true,
        }
    }
}

/// A value a spring moves: a length or a unit fraction.
pub(crate) trait SpringTarget: Copy {
    fn to_f32(self) -> f32;
    fn from_f32(value: f32) -> Self;
}

impl SpringTarget for f32 {
    fn to_f32(self) -> f32 {
        self
    }
    fn from_f32(value: f32) -> Self {
        value
    }
}

impl SpringTarget for Pixels {
    fn to_f32(self) -> f32 {
        f32::from(self)
    }
    fn from_f32(value: f32) -> Self {
        px(value)
    }
}

/// A keyed motion, and the target it was last sent to.
struct Keyed {
    motion: Motion<f32>,
    target: f32,
}

/// `target` followed by a motion kept under `id` in the window's element state: the first value is adopted at once,
/// a new target moves from the value sampled now.
fn follow(
    id: ElementId,
    target: f32,
    transition: Option<Transition>,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let state = window.use_keyed_state(id, cx, |_, _| Keyed {
        motion: Motion::new(target),
        target,
    });
    let now = cx.background_executor().now();
    let reduce = parallax::motion::AppReduceMotion::resolve(cx);
    let value = state.update(cx, |keyed, _| {
        if keyed.target != target {
            keyed.target = target;
            match transition {
                Some(transition) => keyed.motion.to(target, transition),
                None => keyed.motion.set(target),
            }
        }
        let moving = keyed.motion.tick(now, reduce);
        (keyed.motion.value(), moving)
    });
    if value.1 {
        window.request_animation_frame();
    }
    value.0
}

/// `target` eased to along `policy`, keyed by `id` (GPUI Kit's `motion::transition`).
pub(crate) fn transition(
    id: impl Into<TransitionId>,
    target: f32,
    policy: Transition,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    follow(id.into().0, target, Some(policy), window, cx)
}

/// `target` sprung to under `policy`, keyed by `id` (GPUI Kit's `motion::spring`).
pub(crate) fn spring<T: SpringTarget>(
    id: impl Into<TransitionId>,
    target: T,
    policy: impl Into<Glide>,
    window: &mut Window,
    cx: &mut App,
) -> T {
    let policy = policy.into();
    let transition = policy.travel.then_some(Transition::from(policy.spring));
    T::from_f32(follow(id.into().0, target.to_f32(), transition, window, cx))
}

/// How a chart's marks ease: GPUI Kit's `Easing`, a curve.
#[derive(Clone)]
pub(crate) struct Easing(Rc<dyn Curve>);

impl Easing {
    pub(crate) fn linear() -> Self {
        Easing(Rc::new(Curves::LINEAR))
    }

    pub(crate) fn sample(&self, time: f32) -> f32 {
        self.0.transform(time)
    }
}

/// The time through a transition that runs `0` to `1` under `id`, linear; and the curve the transition eases with.
/// GPUI Kit's `Presence`. A spring transition has no curve and runs linear over its settle time.
pub(crate) fn linear_time(
    id: ElementId,
    policy: &Transition,
    window: &mut Window,
    cx: &mut App,
) -> (f32, Easing) {
    let (duration, easing) = match policy {
        Transition::Timing(timing) => (timing.duration, Easing(timing.curve.clone())),
        Transition::Spring(_) => (std::time::Duration::ZERO, Easing::linear()),
    };
    let linear = Transition::from(Timing::new(duration, Curves::LINEAR));
    (follow(id, 1., Some(linear), window, cx), easing)
}

/// A row: GPUI Component's `h_flex`.
pub(crate) fn h_flex() -> Div {
    div().flex().flex_row().items_center()
}

/// A column: GPUI Component's `v_flex`.
pub(crate) fn v_flex() -> Div {
    div().flex().flex_col()
}

/// GPUI Component's `Colorize`: the one method the charts call.
pub(crate) trait Colorize {
    /// `self` mixed with `other`: `factor` of `other`.
    fn mix(self, other: Hsla, factor: f32) -> Hsla;
}

impl Colorize for Hsla {
    fn mix(self, other: Hsla, factor: f32) -> Hsla {
        let (a, b) = (Rgba::from(self), Rgba::from(other));
        let lerp = |x: f32, y: f32| x + (y - x) * factor;
        Rgba {
            r: lerp(a.r, b.r),
            g: lerp(a.g, b.g),
            b: lerp(a.b, b.b),
            a: lerp(a.a, b.a),
        }
        .into()
    }
}

/// Lets a popup layer extend past its window: only GPUI Fast does, so here it keeps the layer where it is.
pub(crate) trait ExtendBeyondWindow {
    fn extend_beyond_window(self, cx: &App) -> Self;
}

impl ExtendBeyondWindow for Deferred {
    fn extend_beyond_window(self, _: &App) -> Self {
        self
    }
}

/// A semibold run of text: GPUI Component's `font_semibold`.
pub(crate) trait FontSemibold: Styled + Sized {
    fn font_semibold(self) -> Self {
        self.font_weight(FontWeight::SEMIBOLD)
    }
}

impl<T: Styled> FontSemibold for T {}

/// The theme's popup surface: GPUI Component's `popover_style`.
pub(crate) trait PopoverStyle: Styled + Sized {
    fn popover_style(self, cx: &App) -> Self {
        use parallax::widgets::ActiveTheme as _;
        let theme = cx.theme();
        self.bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border)
            .rounded(theme.radius.md)
            .shadow_md()
    }
}

impl<T: Styled> PopoverStyle for T {}
