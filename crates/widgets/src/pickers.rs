// Shares the elastic slider's and switch's machinery (fixed-step clock, `Part`, `Rule`, springs) and the owner's
// baseline (docs/widget-harness.md): every part on whole device pixels, every number a derived field, every motion a
// spring that retargets from where it is.

//! The picker family's shared kit: a [`Subject`] is a pure motion model plus its drawn parts; [`PickerState`] holds it
//! with a clock, focus and a journal, and [`Picker`] draws any subject on a canvas, so the calendar, the fields, the
//! date picker, the time dial and the colour picker share one element, one paint table and one input path.

use std::rc::Rc;

use gpui::{
    App, Bounds, ContentMask, Context, Entity, EventEmitter, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextAlign, TextRun, TouchDragKind, Window,
    canvas, div, point, px, size,
};
use parallax_motion::touch_physics::{SpringState, spring_step};

use crate::ActiveTheme as _;
use crate::slider::elastic::{Clock, Part, Rule, Timed, elastic_font};
use crate::switch::elastic::{contrast, mix};
use crate::{TouchHold, TouchPointer, on_touch_pointer};

/// The picker family's base numbers. Every widget's metrics and tuning derive from these, as the switch's do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickerBase {
    /// Grid unit, px: even, so half of any multiple lands on a whole pixel at 1x (shared with the slider).
    pub u: f32,
    /// Minimum touch target, px (Fitts; Apple HIG 44 pt, WCAG 2.5.8 24 px minimum).
    pub target: f32,
    /// The golden ratio.
    pub phi: f32,
    /// Line-height ratio for text boxes (√2, inside the 1.3–1.5 UI band).
    pub line: f32,
    /// Body font size, px (the owner's 14).
    pub font: f32,
    /// The travelling indicator's spring: damping ratio (1: no bounce, owner's Encouraged #13).
    pub settle_zeta: f32,
    /// Its settling time, s (Material medium 300 ms).
    pub settle_time: f32,
    /// The stretch spring's damping ratio (0.7: the squash may overshoot, damped).
    pub stretch_zeta: f32,
    /// The stretch spring's settling time, s (Material short 200 ms).
    pub stretch_time: f32,
    /// Most a knob stretches with speed (owner's Encouraged #5: 12%).
    pub stretch_max: f32,
    /// The details' lag behind the body, s (Overlap: the owner's 70–120 ms staggers).
    pub detail_lag_time: f32,
    /// Least contrast for non-text parts (WCAG 1.4.11 non-text contrast 3:1).
    pub contrast: f32,
    /// Least contrast for text (WCAG 1.4.3 text 4.5:1).
    pub text_contrast: f32,
}

impl PickerBase {
    /// Today's base numbers.
    pub const DEFAULT: Self = Self {
        u: 2.,
        target: 44.,
        phi: std::f32::consts::GOLDEN_RATIO,
        line: std::f32::consts::SQRT_2,
        font: 14.,
        settle_zeta: 1.,
        settle_time: 0.3,
        stretch_zeta: 0.7,
        stretch_time: 0.2,
        stretch_max: 0.12,
        detail_lag_time: 0.1,
        contrast: 3.,
        text_contrast: 4.5,
    };
}

impl Default for PickerBase {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// A colour role of the theme. A new role is a variant here and a row in [`Role::of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The page behind a widget.
    Background,
    /// Text on the page.
    Foreground,
    /// A field's fill (the theme's quiet action colour).
    Field,
    /// The selection: indicators, hands, highlights.
    Primary,
    /// Text on the selection.
    OnPrimary,
    /// Quiet text: placeholders, disabled.
    Quiet,
    /// The focus ring.
    Ring,
}

impl Role {
    /// The theme's colour for this role; disabled widgets use the muted roles (WCAG exempts them), never opacity.
    pub fn of(self, cx: &App, disabled: bool) -> Hsla {
        let c = cx.theme().colors;
        match (self, disabled) {
            (Role::Background, _) => c.background,
            (Role::Foreground, false) => c.foreground,
            (Role::Field, false) => c.secondary,
            (Role::Primary, false) => c.primary,
            (Role::OnPrimary, false) => c.primary_foreground,
            (Role::Quiet, _) => c.muted_foreground,
            (Role::Ring, _) => c.ring,
            (Role::Foreground | Role::OnPrimary, true) => c.muted_foreground,
            (Role::Field | Role::Primary, true) => c.muted,
        }
    }
}

/// A fill: a role, two roles mixed (a colour that follows a travelling indicator), or a fixed colour (the picked one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Colour {
    /// A theme role.
    Role(Role),
    /// `a` to `b` by `t`.
    Mix(Role, Role, f32),
    /// A colour the widget itself owns.
    Raw(Hsla),
    /// Text in a field's slot: its colour at rest is the foreground (or, for a placeholder, the muted role mixed
    /// toward the foreground just until it reaches that contrast on the field fill), turning to the on-selection
    /// colour as the highlight arrives (`near`); `shown` fades it to the slot's actual background, which is the field
    /// fill turning to the selection colour with `near`, so a fade never passes through a colour the slot lacks.
    Slot {
        /// The role the text has at rest (foreground, primary for today, quiet when inactive).
        rest: Role,
        /// The surface the slot sits on.
        ground: Role,
        /// How much the highlight covers the slot, 0 to 1.
        near: f32,
        /// How visible the text is, 0 to 1.
        shown: f32,
        /// A placeholder's least contrast on the field fill (WCAG 1.4.3), when it is one.
        placeholder: Option<f32>,
    },
}

impl Colour {
    fn of(self, cx: &App, disabled: bool) -> Hsla {
        match self {
            Colour::Role(r) => r.of(cx, disabled),
            Colour::Mix(a, b, t) => mix(a.of(cx, disabled), b.of(cx, disabled), t),
            Colour::Raw(c) => c,
            Colour::Slot {
                rest: role,
                ground,
                near,
                shown,
                placeholder,
            } => {
                let (fill, quiet, fg) = (
                    ground.of(cx, disabled),
                    Role::Quiet.of(cx, disabled),
                    role.of(cx, disabled),
                );
                // The placeholder: muted mixed toward the foreground until it reads (per theme).
                let rest = match placeholder {
                    Some(min) if !disabled => (0..=50)
                        .map(|i| mix(quiet, Role::Foreground.of(cx, false), i as f32 / 50.))
                        .find(|c| contrast(*c, fill) >= min)
                        .unwrap_or(Role::Foreground.of(cx, false)),
                    Some(_) => quiet,
                    None => fg,
                };
                let back = mix(fill, Role::Primary.of(cx, disabled), near);
                mix(
                    mix(rest, Role::OnPrimary.of(cx, disabled), near),
                    back,
                    1. - shown,
                )
            }
        }
    }
}

/// How a drawn part is painted. Add a variant and a row in [`Draw`]'s painter to draw something new.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// Not drawn: a hit and measuring box.
    Bare,
    /// A filled rounded rectangle.
    Fill(Colour),
    /// An outline of this width (device px), just inside the part's bounds.
    Ring(Colour, f32),
    /// Text in the box, centred or at its start.
    Text {
        /// The text.
        text: String,
        /// Font size, logical px.
        size: f32,
        /// Colour.
        colour: Colour,
        /// Centred in the box (else at its start edge).
        centred: bool,
    },
    /// A `parallax-icons` icon by name, on its 24 keyline box centred in the part's box.
    Icon(&'static str, Colour),
    /// A stroke from one point to another, device px, this wide.
    Line(Colour, f32, (f32, f32), (f32, f32)),
    /// A two-stop linear gradient (GPUI angle in degrees) over a rounded rectangle.
    Gradient {
        /// GPUI's gradient angle.
        angle: f32,
        /// Colour at the start.
        from: Hsla,
        /// Colour at the end.
        to: Hsla,
    },
}

/// Which corners a part rounds: a bar of segments rounds only its outer ends, so the caps are exact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// All four.
    All,
    /// The left two.
    Left,
    /// The right two.
    Right,
}

/// One drawn part: its box (device px, whole), its corner radius (device px), how it is painted, and what clips it.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    /// Name and bounds, as the harness measures them (opacity 0: not drawn).
    pub part: Part,
    /// Corner radius, device px.
    pub radius: f32,
    /// How it is painted.
    pub look: Look,
    /// The box it is clipped to, device px.
    pub clip: Option<Bounds<f32>>,
    /// Which corners the radius rounds.
    pub round: Round,
}

impl Draw {
    /// A drawn part.
    pub fn new(name: &'static str, bounds: Bounds<f32>, radius: f32, look: Look) -> Self {
        Self {
            part: Part {
                name,
                bounds,
                opacity: 1.,
            },
            radius,
            look,
            clip: None,
            round: Round::All,
        }
    }

    /// The same, clipped to `clip`.
    pub fn clipped(mut self, clip: Bounds<f32>) -> Self {
        self.clip = Some(clip);
        self
    }

    /// The same, rounding only these corners.
    pub fn rounded(mut self, round: Round) -> Self {
        self.round = round;
        self
    }

    /// The same, drawn only when `shown`.
    pub fn when(mut self, shown: bool) -> Self {
        self.part.opacity = f32::from(u8::from(shown));
        self
    }
}

/// What a subject lays out and measures with.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    /// The widget's top-left, logical px.
    pub origin: Point<Pixels>,
    /// The width it was given, logical px.
    pub width: f32,
    /// Device pixels per logical pixel.
    pub scale: f32,
    /// Whether the focus ring shows (keyboard focus).
    pub ring: bool,
    /// Width of a text at a font size, logical px.
    pub measure: &'a dyn Fn(&str, f32) -> f32,
}

/// A pointer event, logical px from the widget's top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ptr {
    /// Went down.
    Down(f32, f32),
    /// Moved while held.
    Move(f32, f32),
    /// Let go.
    Up,
}

/// A picker widget's motion model and drawing. Implementors are plain values advanced by an explicit clock.
pub trait Subject: Clone + std::fmt::Debug + PartialEq + 'static {
    /// Sizes.
    type Metrics: Copy + std::fmt::Debug + PartialEq + 'static;
    /// The feel.
    type Tuning: Copy + std::fmt::Debug + PartialEq + 'static;
    /// What can happen to it.
    type Input: Copy + std::fmt::Debug + PartialEq + 'static;
    /// The accessible role.
    const ROLE: gpui::Role;
    /// The finger drag the widget competes for (none: a finger's pan scrolls what holds it). A widget whose
    /// pointer moves do something sets it.
    const TOUCH_DRAG: Option<TouchDragKind> = None;

    /// This widget's sizes and feel in the theme.
    fn tokens(tokens: &PickerTokens) -> (Self::Metrics, Self::Tuning);
    /// The clock time reached, s.
    fn time(&self) -> f64;
    /// Sets the clock time without stepping.
    fn set_time(&mut self, t: f64);
    /// Steps the springs up to `t`.
    fn advance_to(&mut self, t: f64);
    /// Advances to the input's time, then applies it.
    fn apply(&mut self, timed: Timed<Self::Input>);
    /// Whether anything still moves.
    fn moving(&self) -> bool;
    /// Whether a pointer holds the widget.
    fn held(&self) -> bool;
    /// Takes the feel.
    fn set_tuning(&mut self, tuning: Self::Tuning);
    /// The same model let go: no pointer holds it.
    fn released(self) -> Self;
    /// The size, logical px, for a width.
    fn size(m: &Self::Metrics, width: f32) -> (f32, f32);
    /// The parts, in drawing order, device px.
    fn draws(&self, m: &Self::Metrics, f: &Frame) -> Vec<Draw>;
    /// What a pointer event does.
    fn pointer(&self, m: &Self::Metrics, f: &Frame, ptr: Ptr) -> Vec<Self::Input>;
    /// What a key does (`shift` held).
    fn key(&self, key: &str, shift: bool) -> Option<Self::Input>;
    /// The input that tells the model its size (laid out px), when it needs one.
    fn resize(&self, m: &Self::Metrics, width: f32) -> Option<Self::Input>;
    /// Takes the metrics each frame, for a model whose motion depends on them (the colour picker's thumb travel).
    /// Most models need nothing.
    fn fit(&mut self, _m: &Self::Metrics) {}
    /// The geometry table.
    fn rules(m: &Self::Metrics, t: &Self::Tuning) -> Vec<Rule>;
    /// Whether `rule` holds now.
    fn applies(&self, rule: &Rule) -> bool;
    /// The value as text (the accessible value).
    fn value_text(&self) -> String;
    /// What gaining or losing keyboard focus does (the field's segment highlight); most widgets ignore it.
    fn focus(&self, _on: bool) -> Option<Self::Input> {
        None
    }
    /// The accessible nodes laid over the canvas, in logical px from the widget's top-left (cells, headings).
    fn a11y(&self, _m: &Self::Metrics, _width: f32) -> Vec<Node> {
        Vec::new()
    }
}

/// One accessible node over a canvas-drawn part.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Its spoken name.
    pub label: String,
    /// Its role.
    pub role: gpui::Role,
    /// Its box, logical px: left, top, width, height.
    pub at: (f32, f32, f32, f32),
    /// Whether it is the selected one.
    pub selected: bool,
    /// Whether it cannot be picked.
    pub disabled: bool,
}

/// The picker family's defaults in the theme (`theme.parts.pickers`): a brand sets them app-wide; an instance's
/// `.metrics(..)` / `.tuning(..)` win over them.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct PickerTokens {
    /// The calendar.
    pub calendar: crate::calendar::elastic::CalendarTokens,
    /// The date and time fields.
    pub field: crate::time_field::elastic::FieldTokens,
    /// The date picker.
    pub date_picker: crate::date_picker::elastic::DatePickerTokens,
    /// The time dial.
    pub time_dial: crate::time_dial::elastic::DialTokens,
    /// The colour picker.
    pub colour: crate::color_picker::elastic::ColourTokens,
}

/// Steps `s` toward `target` with a spring `(k, c)`.
pub(crate) fn go(s: &mut SpringState, target: f32, (k, c): (f32, f32), dt: f32) {
    spring_step(s, target, k, c, dt);
}

/// Whether `s` rests at `target`.
pub(crate) fn rests(s: &SpringState, target: f32) -> bool {
    s.v == 0. && s.x == target
}

/// The state: the model, its clock, focus, and whether it is disabled.
pub struct PickerState<S: Subject> {
    /// The motion.
    pub model: S,
    /// Where time comes from.
    pub clock: Clock,
    /// Every input since recording began, when recording.
    pub journal: Option<Vec<Timed<S::Input>>>,
    /// Disabled: no input, muted colours.
    pub disabled: bool,
    /// Keyboard focus.
    pub focus: FocusHandle,
    /// A finger's drag, which the model takes as the pointer's down, moves and up.
    touch: TouchHold,
    /// Whether the model was last told it has focus (see [`Subject::focus`]).
    focused: bool,
}

/// The value changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed(pub String);

impl<S: Subject> EventEmitter<Changed> for PickerState<S> {}

impl<S: Subject> PickerState<S> {
    /// Over `model` on the live clock.
    pub fn new(mut model: S, cx: &mut Context<Self>) -> Self {
        let clock = Clock::Live(web_time::Instant::now());
        model.set_time(clock.now());
        Self {
            model,
            clock,
            journal: None,
            disabled: false,
            focus: cx.focus_handle(),
            touch: TouchHold::IDLE,
            focused: false,
        }
    }

    /// Applies `input` now: records it, advances the model, emits a change.
    pub fn input(&mut self, input: S::Input, cx: &mut Context<Self>) {
        let timed = Timed {
            t: self.clock.now(),
            input,
        };
        if let Some(journal) = &mut self.journal {
            journal.push(timed);
        }
        let was = self.model.value_text();
        self.model.apply(timed);
        let now = self.model.value_text();
        if now != was {
            cx.emit(Changed(now));
        }
        cx.notify();
    }
}

type PartsHook = Box<dyn Fn(&[Part], &mut Window, &mut App)>;

/// The element for any [`Subject`]: draws its parts on a canvas and routes the pointer and keys to it.
#[derive(IntoElement)]
pub struct Picker<S: Subject> {
    state: Entity<PickerState<S>>,
    label: SharedString,
    width: f32,
    metrics: Option<S::Metrics>,
    tuning: Option<S::Tuning>,
    on_parts: Option<PartsHook>,
}

impl<S: Subject> Picker<S> {
    /// A picker over `state`, `width` logical px wide.
    pub fn new(state: &Entity<PickerState<S>>, width: f32) -> Self {
        Self {
            state: state.clone(),
            label: "".into(),
            width,
            metrics: None,
            tuning: None,
            on_parts: None,
        }
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: S::Metrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: S::Tuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// The accessible label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Debug hook: `hook` gets every drawn part each paint, in device px.
    pub fn on_parts(mut self, hook: impl Fn(&[Part], &mut Window, &mut App) + 'static) -> Self {
        self.on_parts = Some(Box::new(hook));
        self
    }
}

/// Width of `text` at `size` px in `font`, logical px.
pub fn measure_text(window: &Window, font: &gpui::Font, text: &str, size: f32) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: font.clone(),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .shape_line(text.to_string().into(), px(size), &[run], None)
            .width,
    )
}

/// The theme's (or instance's) metrics and tuning for `S`.
fn resolved<S: Subject>(
    cx: &App,
    metrics: Option<S::Metrics>,
    tuning: Option<S::Tuning>,
) -> (S::Metrics, S::Tuning) {
    let (m, t) = S::tokens(&cx.theme().parts.pickers);
    (metrics.unwrap_or(m), tuning.unwrap_or(t))
}

impl<S: Subject> RenderOnce for Picker<S> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (metrics, tuning) = resolved::<S>(cx, self.metrics, self.tuning);
        let state = self.state.clone();
        state.update(cx, |s, _| {
            let now = s.clock.now();
            s.model.advance_to(now);
            s.model.set_tuning(tuning);
            s.model.fit(&metrics);
        });
        let (disabled, focus) = {
            let s = state.read(cx);
            (s.disabled, s.focus.clone())
        };
        let font = elastic_font(window, cx);
        let width = self.width;
        let (w, h) = S::size(&metrics, width);
        let nodes = state.read(cx).model.a11y(&metrics, width);
        let value = SharedString::from(state.read(cx).model.value_text());
        let on_parts = self.on_parts;
        let paint_state = state.clone();
        let key_state = state.clone();
        let ring_focus = focus.clone();
        let label = self.label.clone();
        div()
            .id(("picker", state.entity_id()))
            .track_focus(&focus)
            .role(S::ROLE)
            .aria_label(label)
            .aria_value(value)
            .aria_disabled(disabled)
            .relative()
            .w(px(w))
            .h(px(h))
            .children(
                // Behind the canvas, so the pointer still reaches it: one accessible node per cell or heading.
                nodes.into_iter().enumerate().map(|(i, n)| {
                    let (x, y, nw, nh) = n.at;
                    div()
                        .id(("picker-node", i))
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .w(px(nw))
                        .h(px(nh))
                        .role(n.role)
                        .aria_label(SharedString::from(n.label))
                        .aria_selected(n.selected)
                        .aria_disabled(n.disabled)
                }),
            )
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                let shift = event.keystroke.modifiers.shift;
                let input = key_state
                    .read(cx)
                    .model
                    .key(event.keystroke.key.as_str(), shift);
                if let Some(input) = input.filter(|_| !key_state.read(cx).disabled) {
                    key_state.update(cx, |s, cx| s.input(input, cx));
                    cx.stop_propagation();
                }
            })
            .child(
                canvas(
                    move |bounds, window, _| {
                        window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, cx| {
                        let s = window.scale_factor();
                        let measure_font = font.clone();
                        let text_system = window.text_system().clone();
                        let measure = move |text: &str, size: f32| {
                            let run = TextRun {
                                len: text.len(),
                                font: measure_font.clone(),
                                color: gpui::black(),
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            };
                            f32::from(
                                text_system
                                    .shape_line(text.to_string().into(), px(size), &[run], None)
                                    .width,
                            )
                        };
                        // Tell the model its laid-out size when it changed (as the switch's travel).
                        let resize = paint_state.read(cx).model.resize(&metrics, width);
                        if let Some(input) = resize {
                            paint_state.update(cx, |st, cx| st.input(input, cx));
                        }
                        // Focus reaches the model from the handle, so keyboard focus, a pick and a focus move away all count.
                        let on = ring_focus.is_focused(window);
                        if paint_state.read(cx).focused != on {
                            paint_state.update(cx, |st, cx| {
                                st.focused = on;
                                if let Some(input) = st.model.focus(on) {
                                    st.input(input, cx);
                                }
                            });
                        }
                        let model = paint_state.read(cx).model.clone();
                        let disabled = paint_state.read(cx).disabled;
                        let frame = Frame {
                            origin: bounds.origin,
                            width,
                            scale: s,
                            ring: ring_focus.is_focused(window) && window.last_input_was_keyboard(),
                            measure: &measure,
                        };
                        let draws = model.draws(&metrics, &frame);
                        let logical = |b: &Bounds<f32>| {
                            Bounds::new(
                                point(px(b.origin.x / s), px(b.origin.y / s)),
                                size(px(b.size.width / s), px(b.size.height / s)),
                            )
                        };
                        for draw in draws.iter().filter(|d| d.part.opacity > 0.) {
                            let paint = |window: &mut Window, cx: &mut App| {
                                paint_draw(
                                    draw,
                                    &logical(&draw.part.bounds),
                                    s,
                                    disabled,
                                    &font,
                                    window,
                                    cx,
                                )
                            };
                            match &draw.clip {
                                Some(clip) => window.with_content_mask(
                                    Some(ContentMask {
                                        bounds: logical(clip),
                                    }),
                                    |window| paint(window, cx),
                                ),
                                None => paint(window, cx),
                            }
                        }
                        if let Some(hook) = &on_parts {
                            let parts: Vec<Part> = draws.iter().map(|d| d.part.clone()).collect();
                            hook(&parts, window, cx);
                        }
                        if model.moving() && matches!(paint_state.read(cx).clock, Clock::Live(_)) {
                            window.request_animation_frame();
                        }
                        let origin = bounds.origin;
                        let rel = move |p: Point<Pixels>| {
                            (f32::from(p.x - origin.x), f32::from(p.y - origin.y))
                        };
                        // One pointer step into the model, the mouse's or a finger's: a press, then moves and the
                        // release while held.
                        let step = Rc::new(
                            move |st: &mut PickerState<S>,
                                  ptr: Ptr,
                                  cx: &mut Context<PickerState<S>>| {
                                if !matches!(ptr, Ptr::Down(..)) && !st.model.held() {
                                    return;
                                }
                                let frame = Frame {
                                    origin,
                                    width,
                                    scale: s,
                                    ring: false,
                                    measure: &measure,
                                };
                                for input in st.model.pointer(&metrics, &frame, ptr) {
                                    st.input(input, cx);
                                }
                            },
                        );
                        // Touch: a won finger drag feeds the mouse's down, moves and up.
                        if let Some(kind) = S::TOUCH_DRAG {
                            let touch_hit = hitbox.clone();
                            let touch_step = step.clone();
                            on_touch_pointer(
                                window,
                                &paint_state,
                                kind,
                                |st| &mut st.touch,
                                move |st, _, window| touch_hit.is_hovered(window) && !st.disabled,
                                move |st, pointer, window, cx| {
                                    let ptr = match pointer {
                                        TouchPointer::Down(at) => {
                                            window.focus(&st.focus, cx);
                                            let (x, y) = rel(at);
                                            Ptr::Down(x, y)
                                        }
                                        TouchPointer::Move(at) => {
                                            let (x, y) = rel(at);
                                            Ptr::Move(x, y)
                                        }
                                        TouchPointer::Up => Ptr::Up,
                                    };
                                    touch_step(st, ptr, cx);
                                },
                            );
                        }
                        let press_state = paint_state.clone();
                        let press_step = step.clone();
                        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                            if phase.bubble()
                                && event.button == MouseButton::Left
                                && hitbox.is_hovered(window)
                                && !press_state.read(cx).disabled
                            {
                                let (x, y) = rel(event.position);
                                press_state.update(cx, |st, cx| {
                                    if st.touch.press(window) {
                                        window.focus(&st.focus, cx);
                                        press_step(st, Ptr::Down(x, y), cx);
                                    }
                                });
                            }
                        });
                        if model.held() {
                            let move_state = paint_state.clone();
                            let move_step = step.clone();
                            window.on_mouse_event(
                                move |event: &MouseMoveEvent, phase, window, cx| {
                                    if phase.bubble() {
                                        let (x, y) = rel(event.position);
                                        move_state.update(cx, |st, cx| {
                                            if st.touch.is_own(window) {
                                                move_step(st, Ptr::Move(x, y), cx);
                                            }
                                        });
                                    }
                                },
                            );
                        }
                        // Every frame: a touch tap's up comes in the same frame as its down.
                        let up_state = paint_state.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() && event.button == MouseButton::Left {
                                up_state.update(cx, |st, cx| {
                                    if st.touch.release(window) {
                                        step(st, Ptr::Up, cx);
                                    }
                                });
                            }
                        });
                    },
                )
                .size_full(),
            )
    }
}

/// Paints one part. Look → how it is drawn; a new [`Look`] adds a row.
fn paint_draw(
    draw: &Draw,
    b: &Bounds<Pixels>,
    s: f32,
    disabled: bool,
    font: &gpui::Font,
    window: &mut Window,
    cx: &mut App,
) {
    let radius = px(draw.radius / s);
    let none = px(0.);
    let corners = match draw.round {
        Round::All => gpui::Corners::all(radius),
        Round::Left => gpui::Corners {
            top_left: radius,
            bottom_left: radius,
            top_right: none,
            bottom_right: none,
        },
        Round::Right => gpui::Corners {
            top_left: none,
            bottom_left: none,
            top_right: radius,
            bottom_right: radius,
        },
    };
    match &draw.look {
        Look::Bare => {}
        Look::Fill(c) => {
            window.paint_quad(gpui::fill(*b, c.of(cx, disabled)).corner_radii(corners))
        }
        Look::Ring(c, width) => window.paint_quad(gpui::quad(
            *b,
            gpui::Corners::all(radius),
            gpui::transparent_black(),
            gpui::Edges::all(px(width / s)),
            c.of(cx, disabled),
            gpui::BorderStyle::Solid,
        )),
        Look::Gradient { angle, from, to } => window.paint_quad(
            gpui::fill(
                *b,
                gpui::linear_gradient(
                    *angle,
                    gpui::linear_color_stop(*from, 0.),
                    gpui::linear_color_stop(*to, 1.),
                ),
            )
            .corner_radii(corners),
        ),
        Look::Text {
            text,
            size: font_size,
            colour,
            centred,
        } => {
            if text.is_empty() {
                return;
            }
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: colour.of(cx, disabled),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window.text_system().shape_line(
                SharedString::from(text.clone()),
                px(*font_size),
                &[run],
                None,
            );
            let x = if *centred {
                b.origin.x + (b.size.width - line.width) / 2.
            } else {
                b.origin.x
            };
            let origin = point(x, b.origin.y);
            if let Err(error) = line.paint(origin, b.size.height, TextAlign::Left, None, window, cx)
            {
                log::warn!("picker: {error}");
            }
        }
        Look::Icon(name, c) => {
            let Some(data) = parallax_icons::lookup(name) else {
                return;
            };
            let paths: Vec<_> = data
                .paths
                .iter()
                .filter_map(|d| parallax_icons::parse_path(d).ok())
                .collect();
            let mut style = cx
                .try_global::<parallax_icons::IconTheme>()
                .map(|t| t.style)
                .unwrap_or_default();
            // The 24 keyline box, centred in the part's box: the icon never moves with the part's phase.
            style.size = px(parallax_icons::GRID);
            parallax_icons::paint_paths(&paths, *b, &style, c.of(cx, disabled), window);
        }
        Look::Line(c, width, from, to) => {
            let mut path = gpui::PathBuilder::stroke(px(width / s));
            path.move_to(point(px(from.0 / s), px(from.1 / s)));
            path.line_to(point(px(to.0 / s), px(to.1 / s)));
            if let Ok(path) = path.build() {
                window.paint_path(path, c.of(cx, disabled));
            }
        }
    }
}

pub use crate::surface::best_on;
