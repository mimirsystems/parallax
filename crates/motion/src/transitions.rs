// Ported from flutter/flutter @ 3.50.1 (ae9b586f34a8443573f82ef57c3bf914a908cbf7):
// packages/flutter/lib/src/material/page_transitions_theme.dart (`PageTransitionsTheme._defaultBuilders`, the
// builders' `transitionDuration`), packages/flutter/lib/src/widgets/page_transitions_builder.dart
// (`PageTransitionsBuilder.transitionDuration`), packages/flutter/lib/src/cupertino/route.dart
// (`CupertinoRouteTransitionMixin.kTransitionDuration`, `barrierColor`) and packages/flutter/lib/src/widgets/routes.dart
// (`ModalRoute.barrierCurve`). Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Page transitions: Flutter's per-platform route transitions (Cupertino's slide, Material's zoom, fade forwards and
//! fade upwards, Android's predictive back), drawn from a route's [`RouteContext`]. Which one a navigator uses comes
//! from the platform's row of the behaviour table ([`PageTransitions`]); see docs/motion-page-transitions.md.

mod cupertino;
mod element;
mod material;
mod predictive_back;
#[cfg(test)]
mod tests;

use std::time::Duration;

use gpui::{
    AnyElement, App, Global, Hsla, IntoElement, PaintTransform, Pixels, Point, Size, point, rgba,
};

use crate::{
    motion::AnimationStatus,
    navigator::{BackGestureStyle, EdgeSwipe, RouteAnimation, RouteContext},
};
pub use element::PageTransitionElement;

/// A built-in page transition (a Flutter `PageTransitionsBuilder`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTransition {
    /// `CupertinoPageTransitionsBuilder`: slides in from the end edge, the page below moves a third the other way.
    Cupertino,
    /// `ZoomPageTransitionsBuilder` (Android 10): zooms and fades in, the page below zooms out.
    Zoom,
    /// `FadeForwardsPageTransitionsBuilder` (Android 14): slides a quarter in and fades, the page below slides out.
    FadeForwards,
    /// `FadeUpwardsPageTransitionsBuilder` (Android 8): slides up a quarter and fades in.
    FadeUpwards,
    /// `PredictiveBackPageTransitionsBuilder` (Android 14+): fade forwards, but a system back gesture shrinks the page
    /// and shifts it toward the swipe's edge.
    PredictiveBack,
}

impl PageTransition {
    /// Every built-in transition, in the order of the private `SPECS` table (the example's picker lists them).
    pub const ALL: [PageTransition; 5] = [
        PageTransition::Cupertino,
        PageTransition::Zoom,
        PageTransition::FadeForwards,
        PageTransition::FadeUpwards,
        PageTransition::PredictiveBack,
    ];

    fn spec(self) -> &'static Spec {
        // `SPECS` holds a row per variant, in order (the `every_transition_has_a_spec_in_variant_order` test).
        let spec = &SPECS[self as usize];
        debug_assert_eq!(spec.transition, self);
        spec
    }

    /// The route's `transitionDuration` and `reverseTransitionDuration` with this transition.
    pub fn durations(self) -> (Duration, Duration) {
        (self.spec().duration, self.spec().duration)
    }

    /// The colour of the barrier between this route and the ones below at full animation (`ModalRoute.barrierColor`),
    /// `None` for none.
    pub fn barrier_color(self) -> Option<Hsla> {
        self.spec().barrier.map(|color| rgba(color).into())
    }

    /// Wraps `page` in this transition, read from `route`.
    pub fn build(self, route: &RouteContext, page: AnyElement) -> AnyElement {
        PageTransitionElement::new(self, route.clone(), page).into_any_element()
    }
}

/// One built-in transition as data: its durations, barrier, and how it moves its own page (`primary`) and the page
/// below it (`secondary`, Flutter's `delegatedTransition`). To add a transition: a variant, a row here in variant
/// order, and table rows in tests.rs naming the Flutter tests.
struct Spec {
    transition: PageTransition,
    duration: Duration,
    /// `barrierColor` as RGBA.
    barrier: Option<u32>,
    primary: fn(&RouteContext, Size<Pixels>) -> PageFrame,
    secondary: fn(&RouteContext, Size<Pixels>) -> PageFrame,
}

/// `PageTransitionsBuilder.transitionDuration`'s default.
const DEFAULT_DURATION: Duration = Duration::from_millis(300);
/// `FadeForwardsPageTransitionsBuilder.kTransitionMilliseconds` (Predictive back's too).
const FADE_FORWARDS_DURATION: Duration = Duration::from_millis(450);

const SPECS: [Spec; 5] = [
    Spec {
        transition: PageTransition::Cupertino,
        // `CupertinoRouteTransitionMixin.kTransitionDuration`, "a relatively rigorous eyeball estimation".
        duration: Duration::from_millis(500),
        // `_kCupertinoPageTransitionBarrierColor`, for routes that are not fullscreen dialogs.
        barrier: Some(0x00000018),
        primary: cupertino::primary,
        secondary: cupertino::secondary,
    },
    Spec {
        transition: PageTransition::Zoom,
        duration: DEFAULT_DURATION,
        barrier: None,
        primary: material::zoom_primary,
        secondary: material::zoom_secondary,
    },
    Spec {
        transition: PageTransition::FadeForwards,
        duration: FADE_FORWARDS_DURATION,
        barrier: None,
        primary: material::fade_forwards_primary,
        secondary: material::fade_forwards_secondary,
    },
    Spec {
        transition: PageTransition::FadeUpwards,
        duration: DEFAULT_DURATION,
        barrier: None,
        primary: material::fade_upwards_primary,
        secondary: material::fade_upwards_secondary,
    },
    Spec {
        transition: PageTransition::PredictiveBack,
        duration: FADE_FORWARDS_DURATION,
        barrier: None,
        primary: predictive_back::primary,
        secondary: predictive_back::secondary,
    },
];

/// Where and how a page paints during its transition: moved by `transform` (patch 0098's, in coordinates whose origin
/// is the page's centre, so its scale is about the centre), faded by `opacity`. Paint only: layout and hitboxes stay
/// put; the navigator blocks input to moving routes instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageFrame {
    /// The page's paint transform, origin at its centre.
    pub transform: PaintTransform,
    /// The page's opacity, 0 to 1.
    pub opacity: f32,
    /// Painted over the page's bounds behind it, unmoved: Zoom's scrim, fade forwards' background.
    pub backdrop: Option<Hsla>,
    /// Cupertino's edge shadow: the gradient's colour at the page's start edge (`_CupertinoEdgeShadowDecoration`).
    pub edge_shadow: Option<Hsla>,
}

impl PageFrame {
    /// The page painted where it lays out: unmoved, opaque, no backdrop or shadow.
    pub const IDENTITY: Self = Self {
        transform: PaintTransform::IDENTITY,
        opacity: 1.,
        backdrop: None,
        edge_shadow: None,
    };

    /// This frame inside `outer`: this transform then `outer`'s, opacities multiply.
    fn within(self, outer: Self) -> Self {
        Self {
            transform: self.transform.then(outer.transform),
            opacity: self.opacity * outer.opacity,
            backdrop: outer.backdrop.or(self.backdrop),
            edge_shadow: self.edge_shadow.or(outer.edge_shadow),
        }
    }
}

/// How `transition` paints the route in `route` at `size`: its own animation (`primary`) around the motion the route
/// above gives it (`secondary`, the route above's transition, or this one's when the route above has its own).
/// Material's builders wrap the secondary motion in the primary; Cupertino's wrap the other way, which paints the
/// same since it only translates.
pub fn frame(transition: PageTransition, route: &RouteContext, size: Size<Pixels>) -> PageFrame {
    let secondary = route.secondary_transition.unwrap_or(transition);
    let secondary = (secondary.spec().secondary)(route, size);
    (transition.spec().primary)(route, size).within(secondary)
}

/// `DualTransitionBuilder`: `forward` draws while `animation` heads forward (or rests dismissed), `reverse` draws the
/// reversed animation while it heads back (or rests completed). A run reversed midway keeps its builder (the
/// latched direction), playing it backwards. The other builder would get a resting animation, which every ported
/// half draws as no change, so it is left out.
fn dual(
    animation: RouteAnimation,
    forward: impl FnOnce(RouteAnimation) -> PageFrame,
    reverse: impl FnOnce(RouteAnimation) -> PageFrame,
) -> PageFrame {
    match animation.direction {
        AnimationStatus::Dismissed | AnimationStatus::Forward => forward(animation),
        AnimationStatus::Reverse | AnimationStatus::Completed => reverse(animation.reversed()),
    }
}

/// A slide by a fraction of `size` (Flutter's `SlideTransition.position`, `FractionalTranslation`).
fn fractional(size: Size<Pixels>, dx: f32, dy: f32) -> Point<Pixels> {
    point(size.width * dx, size.height * dy)
}

/// A page translated by `translation`, at full scale.
fn translated(translation: Point<Pixels>, opacity: f32) -> PageFrame {
    PageFrame {
        transform: PaintTransform::translate(translation),
        opacity,
        ..PageFrame::IDENTITY
    }
}

/// Flutter's `TextDirection`. GPUI has no layout direction: a navigator takes the app's ([`TextDirection::set_global`],
/// which parallax-widgets' `LayoutDirection` sets from the OS's language), or its own (`Navigator::set_text_direction`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextDirection {
    /// Left to right.
    #[default]
    Ltr,
    /// Right to left: transitions mirror horizontally.
    Rtl,
}

impl gpui::Global for TextDirection {}

impl TextDirection {
    /// The app's direction, left to right until something sets it.
    pub fn global(cx: &gpui::App) -> Self {
        cx.try_global::<TextDirection>()
            .copied()
            .unwrap_or_default()
    }

    /// Sets the app's direction, which every navigator without its own follows. Redraws are the caller's.
    pub fn set_global(self, cx: &mut gpui::App) {
        cx.set_global(self);
    }

    /// `x` mirrored for this direction (`SlideTransition` with `textDirection`, Cupertino's `_convertToLogical`).
    pub(crate) fn mirror(self, x: f32) -> f32 {
        match self {
            TextDirection::Ltr => x,
            TextDirection::Rtl => -x,
        }
    }
}

/// A navigator's page transition defaults: the transition, how back gestures move it, and whether Cupertino's edge
/// drag is on. The behaviour table holds one per target (`Behaviour::page_transitions`); `parallax::run` and
/// `android_main!` set it as this global before app code, every navigator created later starts with it, and
/// `Navigator::set_page_transitions` and the `Route` setters override it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageTransitions {
    /// The page transition routes use.
    pub transition: PageTransition,
    /// How a back gesture moves the top route.
    pub back_gesture: BackGestureStyle,
    /// Whether Cupertino's edge drag is on.
    pub edge_swipe: EdgeSwipe,
}

impl Global for PageTransitions {}

impl PageTransitions {
    /// When nothing set one (GPUI without the facade, tests): `_PageTransitionsThemeTransitionsState`'s fallback
    /// builder, Zoom, with no edge drag.
    pub const FALLBACK: Self = Self {
        transition: PageTransition::Zoom,
        back_gesture: BackGestureStyle::Follow,
        edge_swipe: EdgeSwipe::Off,
    };

    /// The app's defaults, or [`Self::FALLBACK`].
    pub fn current(cx: &App) -> Self {
        cx.try_global::<Self>().copied().unwrap_or(Self::FALLBACK)
    }

    /// These defaults with `transition` in their place. Cupertino's brings its edge drag (Flutter's
    /// `CupertinoPageTransitionsBuilder` wraps the page in its drag) unless `platform_swipes_back` (iOS's UIKit swipe,
    /// Android's predictive back own the screen's edges); any other transition brings none. The one place that
    /// decides the edge drag for a transition: the web's rows and apps that pick a transition use it.
    pub fn with_transition(self, transition: PageTransition, platform_swipes_back: bool) -> Self {
        let edge_swipe = match (transition, platform_swipes_back) {
            (PageTransition::Cupertino, false) => EdgeSwipe::Cupertino,
            (PageTransition::Cupertino, true)
            | (
                PageTransition::Zoom
                | PageTransition::FadeForwards
                | PageTransition::FadeUpwards
                | PageTransition::PredictiveBack,
                _,
            ) => EdgeSwipe::Off,
        };
        Self {
            transition,
            edge_swipe,
            ..self
        }
    }

    /// Sets the defaults navigators created from now on start with.
    pub fn set(self, cx: &mut App) {
        cx.set_global(self);
    }
}
