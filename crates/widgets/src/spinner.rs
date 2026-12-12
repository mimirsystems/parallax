// Ported from longbridge/gpui-kit crates/component/src/spinner.rs and crates/component/src/progress/progress_circle.rs
// @ 57db94a (a cycling indicator; a ring whose value animates, clamped to one turn; no frames under reduced motion,
// `reduced_motion_spinner_is_static_and_requests_no_frame`), with gpui-base's `Progress` semantics
// (crates/base/src/progress.rs: progress indicator role, value as a percentage, none while indeterminate). Copyright
// 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// The two looks port flutter/flutter packages/flutter/lib/src/material/progress_indicator.dart
// (`_CircularProgressIndicatorState`'s head, tail, offset and rotation tweens, `_CircularProgressIndicatorPainter`'s
// arc) and packages/flutter/lib/src/cupertino/activity_indicator.dart (`_CupertinoActivityIndicatorPainter`,
// `_kAlphaValues`, `partiallyRevealed`) @ 3.50.1. Copyright 2014 The Flutter Authors. BSD-3-Clause, see
// third_party/flutter/LICENSE.
//
// The morph look and the contained variant port androidx/androidx compose/material3's `LoadingIndicator` and
// `ContainedLoadingIndicator` (spinner/loading.rs, shapes.rs) @ 5086ec67fb0ed9263046241f1efff502af9cf5ba. Copyright
// 2024 The Android Open Source Project. Apache-2.0, see third_party/androidx/LICENSE.
//
// Dropped: gpui-kit's icon spinner (an icon font Parallax has no part of) and its easing option; Flutter's stroke
// alignment, stroke cap and track gap. Changed: one widget with three looks from the theme (`SpinnerLook`), painted
// with GPUI paths; the loop is a parallax-motion controller (animate.rs).

//! A spinner (activity indicator): Material's circular look, iOS's spokes or Material 3 Expressive's morphing shape,
//! picked by the theme, endless or showing a value, bare or on a round container. See docs/widgets-feedback.md and
//! docs/widgets-loading.md.

mod loading;

use std::{f32::consts::TAU, rc::Rc, time::Duration};

use gpui::{
    App, Bounds, Div, ElementId, Hsla, InteractiveElement, Interactivity, IntoElement,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, point,
    prelude::FluentBuilder as _, px,
};
use parallax_motion::{
    Curve as _, Curves, Transition,
    curves::{Interval, SawTooth},
};

use crate::{
    ActiveTheme as _, Customize, StyleSheet, StyledExt as _,
    animate::{Tracked, cycle, looping},
    theme_feedback::{FeedbackMotionTokens, SpinnerLook, SpinnerTokens},
};
use loading::{
    INDETERMINATE_PERIOD, MorphFrame, MorphSequence, determinate_frame, indeterminate_frame, place,
};

/// A spinner's pieces, for [`Spinner::part`]. A painted part's colour is its style's text colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpinnerPart {
    /// The ring behind a determinate circular spinner.
    Track,
    /// The arc, the spokes or the morphing shape.
    Indicator,
    /// The round fill behind a contained spinner (Material's `ContainedLoadingIndicator`); its colour is its
    /// background.
    Container,
}

/// The transitions a spinner runs; defaults from `theme.feedback`. Change them with [`Spinner::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct SpinnerMotion {
    /// A shown value moving to a new one (`theme.feedback.motion.progress`).
    pub value: Transition,
    /// One turn of the spokes (`theme.feedback.spinner.spokes_period`).
    pub spokes_period: Duration,
    /// The circular look's whole cycle (`theme.feedback.spinner.circular_period`).
    pub circular_period: Duration,
}

impl SpinnerMotion {
    /// The theme's transitions and periods.
    pub fn from_theme(motion: &FeedbackMotionTokens, spinner: &SpinnerTokens) -> Self {
        Self {
            value: motion.progress.clone(),
            spokes_period: spinner.spokes_period,
            circular_period: spinner.circular_period,
        }
    }

    /// Sets how a shown value moves to a new one.
    pub fn value(mut self, transition: impl Into<Transition>) -> Self {
        self.value = transition.into();
        self
    }

    /// Sets how long one turn of the spokes takes.
    pub fn spokes_period(mut self, period: Duration) -> Self {
        self.spokes_period = period;
        self
    }

    /// Sets how long the circular look's whole cycle takes.
    pub fn circular_period(mut self, period: Duration) -> Self {
        self.circular_period = period;
        self
    }
}

/// An activity indicator. Endless by default (screen readers hear a busy progress indicator); with
/// [`Spinner::value`] it fills to that fraction. Its look is the theme's `feedback.spinner.look` unless
/// [`Spinner::look`] picks one; GPUI's `Styled` styles its box (size, colour as `text_color`).
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<SpinnerPart>,
    look: Option<SpinnerLook>,
    contained: bool,
    value: Option<f32>,
    label: Option<SharedString>,
    motion: Option<Customize<SpinnerMotion>>,
}

impl Spinner {
    /// An endless spinner in the theme's look.
    pub fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            look: None,
            contained: false,
            value: None,
            label: None,
            motion: None,
        }
    }

    /// Circular, spokes or morph, over the theme's choice.
    pub fn look(mut self, look: SpinnerLook) -> Self {
        self.look = Some(look);
        self
    }

    /// Draws it on a round container filling its box ([`SpinnerPart::Container`], `theme.colors.secondary`), the
    /// indicator in the container's foreground: Material's `ContainedLoadingIndicator`, for any look.
    pub fn contained(mut self, contained: bool) -> Self {
        self.contained = contained;
        self
    }

    /// Shows progress: the fraction done, `0..=1` (the ring's sweep, or the spokes revealed one by one, Cupertino's
    /// `partiallyRevealed`). `None` spins endlessly.
    pub fn value(mut self, value: Option<f32>) -> Self {
        self.value = value.map(|v| v.clamp(0., 1.));
        self
    }

    /// What screen readers call it ("Loading").
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

crate::state_style::stylable!(
    Spinner,
    SpinnerPart,
    parts,
    "Refines `part` while the spinner is `Busy` (endless).",
    SpinnerMotion,
    motion,
    "Changes its transitions, starting from the theme's.",
);

impl InteractiveElement for Spinner {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for Spinner {}

impl Styled for Spinner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Flutter's `_kIndeterminateCircularDuration` over one path (1333 ms) and one rotation (2222 ms).
const PATH_COUNT: u32 = 2222;
const ROTATION_COUNT: u32 = 1333;
/// `_CircularProgressIndicatorPainter._epsilon`: the shortest sweep drawn.
const EPSILON: f32 = 0.001;

/// Flutter's determinate arc sweep: `max(_epsilon, value * 2π)`, so no value draws nothing and one draws the whole
/// circle.
pub(crate) fn determinate_sweep(value: f32) -> f32 {
    (value * TAU).max(EPSILON)
}

/// `_CircularProgressIndicatorState`'s tweens at controller value `t`, then the painter's arc: (start, sweep) in
/// radians, clockwise from the right, starting at the top (`_startAngle`).
pub(crate) fn circular_arc(t: f32) -> (f32, f32) {
    let path = SawTooth(PATH_COUNT).transform(t);
    let head = Interval {
        begin: 0.,
        end: 0.5,
        curve: Curves::FAST_OUT_SLOW_IN,
    }
    .transform(path);
    let tail = Interval {
        begin: 0.5,
        end: 1.,
        curve: Curves::FAST_OUT_SLOW_IN,
    }
    .transform(path);
    let offset = path;
    let rotation = SawTooth(ROTATION_COUNT).transform(t);
    let start = -TAU / 4. + tail * 0.75 * TAU + rotation * TAU + offset * 0.25 * TAU;
    let sweep = (head * 0.75 * TAU - tail * 0.75 * TAU).max(EPSILON);
    (start, sweep)
}

/// Cupertino's `_kAlphaValues`: each spoke's alpha by its distance behind the bright one.
const ALPHAS: [u8; 8] = [47, 47, 47, 47, 72, 97, 122, 147];
/// `_partiallyRevealedAlpha`.
const REVEALED_ALPHA: u8 = 147;

/// `_CupertinoActivityIndicatorPainter.paint`: spoke `i`'s alpha (clockwise from the top) at loop `position`, or, with
/// `progress` below 1, the revealed spokes at one alpha; `None` for a spoke not drawn.
pub(crate) fn spoke_alphas(position: f32, progress: f32) -> [Option<u8>; 8] {
    let count = ALPHAS.len();
    let active = (count as f32 * position).floor() as isize;
    std::array::from_fn(|i| {
        ((i as f32) < count as f32 * progress).then(|| match progress < 1. {
            true => REVEALED_ALPHA,
            false => ALPHAS[(i as isize - active).rem_euclid(count as isize) as usize],
        })
    })
}

/// The points of an arc from `start` sweeping `sweep` (radians) around `bounds`' centre at `radius`.
fn arc_points(
    bounds: Bounds<Pixels>,
    radius: Pixels,
    start: f32,
    sweep: f32,
) -> Vec<Point<Pixels>> {
    let centre = bounds.center();
    let steps = ((sweep / TAU) * 64.).ceil().max(2.) as usize;
    (0..=steps)
        .map(|step| {
            let angle = start + sweep * step as f32 / steps as f32;
            point(
                centre.x + radius * angle.cos(),
                centre.y + radius * angle.sin(),
            )
        })
        .collect()
}

fn stroke(points: &[Point<Pixels>], width: Pixels, color: Hsla, window: &mut Window) {
    let mut path = PathBuilder::stroke(width);
    for (index, &p) in points.iter().enumerate() {
        match index {
            0 => path.move_to(p),
            _ => path.line_to(p),
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Paints a part into its bounds at a loop phase (`None`: still).
type Paint = Box<dyn Fn(Option<f32>, Bounds<Pixels>, &mut Window)>;

/// What a look draws with: the morph look keeps its morph sequence (built once per spinner and mode).
enum Drawn {
    Circular,
    Spokes,
    Morph(Rc<MorphSequence>),
}

/// What a frame draws.
#[derive(Clone)]
enum Frame {
    /// The ring: a track (determinate only) and an arc.
    Arc {
        start: f32,
        sweep: f32,
        track: Option<Hsla>,
    },
    /// The spokes' alphas.
    Spokes([Option<u8>; 8]),
    /// A morph of the sequence at a progress, turned.
    Morph(Rc<MorphSequence>, MorphFrame),
}

impl RenderOnce for Spinner {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.spinner.then(&self.parts);
        let theme = cx.theme();
        let tokens = theme.feedback.spinner;
        let look = self.look.unwrap_or(tokens.look);
        let motion = SpinnerMotion::from_theme(&theme.feedback.motion, &tokens);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let reduce = theme.motion.reduce_motion;
        let colors = theme.colors;
        let states: Vec<crate::State> = self
            .value
            .is_none()
            .then_some(crate::State::Busy)
            .into_iter()
            .collect();
        let (indicator_style, track_style, container_style) = (
            self.parts.resolve(SpinnerPart::Indicator, &states),
            self.parts.resolve(SpinnerPart::Track, &states),
            self.parts.resolve(SpinnerPart::Container, &states),
        );
        // (contained, look) → default colour: Material's primary arc and shape, iOS's grey spokes; on a container,
        // its foreground (the container part's text colour, else the theme's).
        let default_color = match (self.contained, look) {
            (true, _) => container_style
                .text
                .color
                .unwrap_or(colors.secondary_foreground),
            (false, SpinnerLook::Circular | SpinnerLook::Morph) => colors.primary,
            (false, SpinnerLook::Spokes) => colors.muted_foreground,
        };
        // A painted part's colour: its own text colour, else the spinner's, else the look's default.
        let indicator = indicator_style
            .text
            .color
            .or(self.style.text.color)
            .unwrap_or(default_color);
        let track = track_style.text.color.unwrap_or(indicator.opacity(0.2));
        let stroke_width = tokens.stroke;

        let shown = self.value.map(|value| {
            let state = window.use_keyed_state((self.id.clone(), "value"), cx, |_, _| {
                Tracked::at(value, reduce)
            });
            state
                .update(cx, |shown, cx| {
                    shown.aim(value, &motion.value, true);
                    shown.motion.sample(window, cx)
                })
                .clamp(0., 1.)
        });
        let drawn = match look {
            SpinnerLook::Circular => Drawn::Circular,
            SpinnerLook::Spokes => Drawn::Spokes,
            SpinnerLook::Morph => {
                // Mode → the morph sequence a spinner keeps (a value morphs between two shapes, endless through
                // seven).
                let (key, build): (&str, fn() -> MorphSequence) = match shown {
                    Some(_) => ("morph-determinate", MorphSequence::determinate),
                    None => ("morph-indeterminate", MorphSequence::indeterminate),
                };
                let sequence =
                    window.use_keyed_state((self.id.clone(), key), cx, |_, _| Rc::new(build()));
                Drawn::Morph(sequence.read(cx).clone())
            }
        };
        // What a frame draws at loop phase `t` (`None`: a value, or still under reduced motion).
        let frame = move |t: Option<f32>| match (&drawn, shown) {
            (Drawn::Circular, Some(value)) => Frame::Arc {
                start: -TAU / 4.,
                sweep: determinate_sweep(value),
                track: Some(track),
            },
            (Drawn::Spokes, Some(value)) => Frame::Spokes(spoke_alphas(0., value)),
            (Drawn::Morph(sequence), Some(value)) => Frame::Morph(
                sequence.clone(),
                determinate_frame(value, sequence.morphs.len()),
            ),
            (Drawn::Circular, None) => {
                // Still: three quarters of the ring.
                let (start, sweep) = t.map_or((-TAU / 4., 0.75 * TAU), circular_arc);
                Frame::Arc {
                    start,
                    sweep,
                    track: None,
                }
            }
            (Drawn::Spokes, None) => Frame::Spokes(spoke_alphas(t.unwrap_or(0.), 1.)),
            // Still: the loop's first frame.
            (Drawn::Morph(sequence), None) => Frame::Morph(
                sequence.clone(),
                indeterminate_frame(
                    INDETERMINATE_PERIOD.mul_f64(f64::from(t.unwrap_or(0.))),
                    sequence.morphs.len(),
                ),
            ),
        };
        // Look → one endless loop's period; a value shows still.
        let period = match look {
            SpinnerLook::Circular => motion.circular_period,
            SpinnerLook::Spokes => motion.spokes_period,
            SpinnerLook::Morph => INDETERMINATE_PERIOD,
        };
        let running = match shown {
            Some(_) => None,
            None => cycle((self.id.clone(), "cycle"), period, false, window, cx),
        };

        // Each painted part is a box filling the spinner (styled by its part style), painted at the loop's phase.
        let part = |selector: &'static str, style: &StyleRefinement, running, paint: Paint| {
            div()
                .absolute()
                .size_full()
                .debug_selector(move || selector.into())
                .child(
                    looping(running, move |t, bounds, window, _| {
                        paint(t, bounds, window)
                    })
                    .size_full(),
                )
                .refine_style(style)
        };
        let ring = move |bounds: Bounds<Pixels>| {
            bounds.size.width.min(bounds.size.height) / 2. - stroke_width / 2.
        };
        let track_part = match frame(None) {
            Frame::Arc {
                track: Some(track), ..
            } => Some(part(
                "spinner-track",
                &track_style,
                None,
                Box::new(move |_, bounds, window| {
                    stroke(
                        &arc_points(bounds, ring(bounds), 0., TAU),
                        stroke_width,
                        track,
                        window,
                    )
                }),
            )),
            Frame::Arc { track: None, .. } | Frame::Spokes(_) | Frame::Morph(..) => None,
        };
        let container_part = self.contained.then(|| {
            div()
                .absolute()
                .size_full()
                .rounded_full()
                .bg(colors.secondary)
                .debug_selector(|| "spinner-container".into())
                .refine_style(&container_style)
        });
        let indicator_part = part(
            "spinner-indicator",
            &indicator_style,
            running,
            Box::new(move |t, bounds, window| match frame(t) {
                Frame::Arc { start, sweep, .. } => stroke(
                    &arc_points(bounds, ring(bounds), start, sweep),
                    stroke_width,
                    indicator,
                    window,
                ),
                // Cupertino's tick: from a third of the radius to the rim, a fifth of the radius wide.
                Frame::Spokes(alphas) => {
                    let (centre, radius) = (
                        bounds.center(),
                        bounds.size.width.min(bounds.size.height) / 2.,
                    );
                    for (i, alpha) in alphas.iter().enumerate() {
                        let Some(alpha) = alpha else { continue };
                        let angle = -TAU / 4. + TAU * i as f32 / 8.;
                        let at = |r: Pixels| {
                            point(centre.x + r * angle.cos(), centre.y + r * angle.sin())
                        };
                        stroke(
                            &[at(radius / 3.), at(radius)],
                            radius / 5.,
                            indicator.opacity(*alpha as f32 / 255.),
                            window,
                        );
                    }
                }
                Frame::Morph(sequence, frame) => {
                    let (centre, side) =
                        (bounds.center(), bounds.size.width.min(bounds.size.height));
                    let cubics = place(
                        &sequence.morphs[frame.morph].as_cubics(frame.progress),
                        f32::from(side),
                        sequence.scale_factor,
                        frame.rotation,
                        point(f32::from(centre.x), f32::from(centre.y)),
                    );
                    // Fills the closed outline, as `pathFromCubics` draws a morph.
                    let at = |p: Point<f32>| point(px(p.x), px(p.y));
                    let mut path = PathBuilder::fill();
                    for (index, cubic) in cubics.iter().enumerate() {
                        if index == 0 {
                            path.move_to(at(cubic.anchor0()));
                        }
                        path.cubic_bezier_to(
                            at(cubic.anchor1()),
                            at(cubic.control0()),
                            at(cubic.control1()),
                        );
                    }
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, indicator);
                    }
                }
            }),
        );

        self.base
            .role(Role::ProgressIndicator)
            .when_some(self.label, |this, label| this.aria_label(label))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .map(|this| match self.value {
                Some(value) => this.aria_numeric_value(f64::from(value * 100.)),
                None => this.aria_busy(true),
            })
            .relative()
            .flex_none()
            .size(tokens.size)
            .children(container_part)
            .children(track_part)
            .child(indicator_part)
            .refine_style(&self.style)
    }
}

pub mod elastic;
#[cfg(test)]
mod tests; // the generic spinner: the arc that morphs into a tick
