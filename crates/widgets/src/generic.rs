//! Value in, closure out: the generic (elastic) widgets as controlled builders. The app passes its value each render
//! and gets the user's change in a closure; the widget keeps its spring model itself, keyed by the id, with
//! `window.use_keyed_state`. The pattern is Flutter's controlled widgets (`Switch` / `Slider` `value` + `onChanged`,
//! flutter/flutter packages/flutter/lib/src/material/switch.dart, slider.dart; BSD-3-Clause): the widget shows the
//! app's value, so a change the app ignores springs back.
//!
//! ```ignore
//! Switch::new("big", self.big).label("Big").on_change(cx.listener(|this, on: &bool, _, cx| {
//!     this.big = *on;
//!     cx.notify();
//! }))
//! ```
//!
//! Each builder renders exactly its `Elastic*` widget (they stay for programmatic control and harness recording,
//! over an explicit `Entity<*State>`). Names match the OS-look widgets at the crate root (`Switch`, `Button`, …) on
//! purpose, so they live in this module: `use parallax::widgets::generic::{Button, Slider, Switch};` (an explicit
//! `use` wins over the prelude's glob). See docs/widgets-generic.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, Subscription, Window,
};
use jiff::civil::Date;

use crate::ActiveTheme as _;
use crate::adaptive::OverlayPresentation;
use crate::button_group::elastic::{Chosen, GroupMetrics, GroupState, GroupTuning, Mode};
use crate::carousel::{Carousel as Pages, CarouselEvent, CarouselMotion, CarouselState};
use crate::combobox::elastic::{ElasticCombobox, ElasticComboboxState};
use crate::combobox::{ComboboxEvent, ComboboxState};
use crate::date_picker::elastic::{DatePickerMetrics, DatePickerModel, DatePickerTuning};
use crate::overlays::{
    Body, Content, ElasticOverlay, Input as OverlayInput, MenuMetrics, MenuModel, MenuTuning,
    OverlayEvent, OverlayKind, OverlayModel, OverlayState, TabBarMetrics, TabBarModel,
    TabBarTuning, TabsMetrics, TabsModel, TabsTuning,
};
use crate::pickers::{Changed as PickerChanged, Picker, PickerState};
use crate::select::elastic::{ElasticSelect, ElasticSelectState, ListMetrics, ListTuning};
use crate::select::{SelectEvent, SelectState};
use crate::select_list::SelectItem;
use crate::text_field::elastic::{
    ElasticField, ElasticFieldState, FieldMetrics, FieldTuning, Lead,
};
use crate::text_field::{TextField as Editor, TextFieldEvent};

use crate::button::elastic::{
    ButtonClicked, ButtonMetrics, ButtonTuning, ElasticButton, ElasticButtonState, Icon, Phase,
    Variant,
};
use crate::checkbox::elastic::{Check, CheckInput, CheckboxMetrics, CheckboxState, CheckboxTuning};
use crate::choice_kit::{Changed, ChoiceState, Motion};
use crate::radio::elastic::{RadioInput, RadioMetrics, RadioState, RadioTuning};
use crate::segmented::elastic::{
    SegmentedInput, SegmentedMetrics, SegmentedState, SegmentedTuning,
};
use crate::slider::elastic::{
    ElasticMetrics, ElasticSliderState, ElasticTuning, Hold, Input, Timed,
};
use crate::slider::{SliderEvent, SliderValue};
use crate::spin_button::elastic::{SpinInput, SpinMetrics, SpinState, SpinTuning};
use crate::switch::elastic::{
    ElasticSwitchState, SwitchChanged, SwitchInput, SwitchMetrics, SwitchTuning,
};
use crate::{
    ElasticButtonGroup, ElasticCheckbox, ElasticRadioGroup, ElasticSegmented, ElasticSlider,
    ElasticSpinButton, ElasticSwitch,
};

/// The app's change handler (`cx.listener(…)` fits).
type OnChange<V> = Rc<dyn Fn(&V, &mut Window, &mut App)>;

/// One builder setting, applied to the elastic element once the state exists (at render).
type Edit<E> = Box<dyn FnOnce(E) -> E>;

/// An elastic state a builder can drive from the app's value. One impl per widget: the data the [`bind`] engine
/// reads.
trait Controlled: EventEmitter<Self::Event> + Sized + 'static {
    /// What the app passes in and gets back.
    type Value: Clone + PartialEq + 'static;
    /// What the state emits.
    type Event: 'static;
    /// What `event` reports to the app, given the value it passed last; None for nothing (another event, or the
    /// app's own value coming back). Reads the state as the event leaves it.
    fn report(&self, event: &Self::Event, passed: &Self::Value) -> Option<Self::Value>;
    /// The value the widget shows.
    fn shown(&self) -> Self::Value;
    /// Whether a pointer holds it: the user's value wins until the release.
    fn held(&self) -> bool;
    /// Moves to `value` with the widget's own motion; reports nothing.
    fn show(&mut self, value: Self::Value, window: &mut Window, cx: &mut Context<Self>);
}

/// A builder's memory between frames, kept by `window.use_keyed_state`: the elastic state, the value the app passed
/// last and its handler (both replaced each render, so the handler always sees the app's latest closure), and the
/// last sync with the app.
struct Binding<S: Controlled> {
    state: Entity<S>,
    passed: S::Value,
    on_change: Option<OnChange<S::Value>>,
    /// (the app's value, what the widget showed for it) at the last frame no pointer held it. A model may show a value
    /// other than the app's (a slider off its step grid, a tab past the count): while neither side moves from this
    /// pair, there is nothing to show, so such a value is not shown again on every frame.
    synced: (S::Value, S::Value),
    _changes: Subscription,
}

/// The engine: finds or makes the state under `id`, reports the user's changes to `on_change`, and moves the
/// widget to `value` when it differs and no pointer holds it.
fn bind<S: Controlled>(
    id: ElementId,
    value: S::Value,
    on_change: Option<OnChange<S::Value>>,
    make: impl FnOnce(&S::Value, &mut Window, &mut Context<S>) -> S,
    window: &mut Window,
    cx: &mut App,
) -> Entity<S> {
    let first = value.clone();
    let binding = window.use_keyed_state(id, cx, move |window, cx| {
        let state = cx.new(|cx| make(&first, window, cx));
        let this = cx.entity().downgrade();
        let changes = window.subscribe(&state, cx, move |state, event: &S::Event, window, cx| {
            let Some(binding) = this.upgrade() else {
                return;
            };
            let binding: &Binding<S> = binding.read(cx);
            let report = state.read(cx).report(event, &binding.passed);
            if let (Some(value), Some(on_change)) = (report, binding.on_change.clone()) {
                on_change(&value, window, cx);
            }
        });
        let shown = state.read(cx).shown();
        Binding {
            state,
            passed: first.clone(),
            on_change: None,
            synced: (first, shown),
            _changes: changes,
        }
    });
    let (state, synced) = binding.update(cx, |b, _| {
        b.passed = value.clone();
        b.on_change = on_change;
        (b.state.clone(), b.synced.clone())
    });
    // Show the app's value when it changed, or when the widget moved off what it showed for it (the user's change
    // the app ignored springs back); never while a pointer holds it.
    let shown = state.update(cx, |s, cx| {
        if s.held() {
            return None;
        }
        let (app, showed) = &synced;
        if s.shown() != value && (*app != value || s.shown() != *showed) {
            s.show(value.clone(), window, cx);
        }
        Some(s.shown())
    });
    if let Some(shown) = shown {
        binding.update(cx, |b, _| b.synced = (value, shown));
    }
    state
}

/// The elastic state a builder draws `inner` with (a field around a text field, a select around its behaviour),
/// kept beside the binding: under `id`'s child `part`.
fn beside<W: 'static>(
    id: &ElementId,
    part: &'static str,
    make: impl FnOnce(&mut Context<W>) -> W,
    window: &mut Window,
    cx: &mut App,
) -> Entity<W> {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), part.into());
    window.use_keyed_state(key, cx, |_, cx| make(cx))
}

/// A choice widget's change: the new value, unless it is the app's own.
fn changed<V: PartialEq + Copy>(event: &Changed<V>, passed: &V) -> Option<V> {
    (event.0 != *passed).then_some(event.0)
}

/// Applies `input` to a choice model now, without the user-input path (no event, no journal, even when disabled):
/// the app's value is not the user's.
fn show_choice<M: Motion>(
    s: &mut ChoiceState<M>,
    input: M::Input,
    cx: &mut Context<ChoiceState<M>>,
) {
    let t = s.clock.now();
    s.model.apply(Timed { t, input });
    cx.notify();
}

impl Controlled for ElasticSwitchState {
    type Value = bool;
    type Event = SwitchChanged;
    fn report(&self, event: &SwitchChanged, passed: &bool) -> Option<bool> {
        (event.0 != *passed).then_some(event.0)
    }
    fn shown(&self) -> bool {
        self.on()
    }
    fn held(&self) -> bool {
        matches!(self.model.hold, crate::switch::elastic::Hold::Held { .. })
    }
    fn show(&mut self, on: bool, _: &mut Window, cx: &mut Context<Self>) {
        let t = self.clock.now();
        self.model.apply(Timed {
            t,
            input: SwitchInput::Set(on),
        });
        cx.notify();
    }
}

impl Controlled for ElasticSliderState {
    type Value = f32;
    type Event = SliderEvent;
    fn report(&self, event: &SliderEvent, passed: &f32) -> Option<f32> {
        match event {
            SliderEvent::Change(SliderValue::Single(value)) => (value != passed).then_some(*value),
            SliderEvent::Change(SliderValue::Range(..))
            | SliderEvent::Start(_)
            | SliderEvent::Release(_) => None,
        }
    }
    fn shown(&self) -> f32 {
        self.value()
    }
    fn held(&self) -> bool {
        matches!(self.model.hold, Hold::Held { .. })
    }
    fn show(&mut self, value: f32, _: &mut Window, cx: &mut Context<Self>) {
        // Beside the input path, as the choice widgets' `show_choice`: the app's value is not the user's, so no
        // start, release or change event leaves and the journal stays the user's. The last-emitted value moves
        // with it, so the next user change is measured from the app's value.
        let fraction = (value - self.min) / (self.max - self.min);
        let t = self.clock.now();
        self.model.apply(Timed {
            t,
            input: Input::Jump(fraction.clamp(0., 1.)),
        });
        self.last = self.value();
        cx.notify();
    }
}

impl Controlled for ElasticButtonState {
    type Value = Phase;
    type Event = ButtonClicked;
    fn report(&self, _: &ButtonClicked, passed: &Phase) -> Option<Phase> {
        Some(*passed)
    }
    fn shown(&self) -> Phase {
        self.phase()
    }
    fn held(&self) -> bool {
        false
    }
    fn show(&mut self, phase: Phase, _: &mut Window, cx: &mut Context<Self>) {
        self.set_phase(phase, cx);
    }
}

// The choice widgets: value type and the input that sets it. A new choice widget adds an impl like these.
impl Controlled for CheckboxState {
    type Value = Check;
    type Event = Changed<Check>;
    fn report(&self, event: &Changed<Check>, passed: &Check) -> Option<Check> {
        changed(event, passed)
    }
    fn shown(&self) -> Check {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: Check, _: &mut Window, cx: &mut Context<Self>) {
        show_choice(self, CheckInput::Set(value), cx);
    }
}

impl Controlled for RadioState {
    type Value = Option<usize>;
    type Event = Changed<Option<usize>>;
    fn report(
        &self,
        event: &Changed<Option<usize>>,
        passed: &Option<usize>,
    ) -> Option<Option<usize>> {
        changed(event, passed)
    }
    fn shown(&self) -> Option<usize> {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: Option<usize>, _: &mut Window, cx: &mut Context<Self>) {
        match value {
            Some(i) => show_choice(self, RadioInput::Set(i), cx),
            None => {
                let t = self.clock.now();
                self.model.clear(t);
                cx.notify();
            }
        }
    }
}

impl Controlled for SegmentedState {
    type Value = usize;
    type Event = Changed<usize>;
    fn report(&self, event: &Changed<usize>, passed: &usize) -> Option<usize> {
        changed(event, passed)
    }
    fn shown(&self) -> usize {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: usize, _: &mut Window, cx: &mut Context<Self>) {
        show_choice(self, SegmentedInput::Set(value), cx);
    }
}

impl Controlled for SpinState {
    type Value = i32;
    type Event = Changed<i32>;
    fn report(&self, event: &Changed<i32>, passed: &i32) -> Option<i32> {
        changed(event, passed)
    }
    fn shown(&self) -> i32 {
        self.value()
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, value: i32, _: &mut Window, cx: &mut Context<Self>) {
        show_choice(self, SpinInput::Set(value), cx);
    }
}

/// Wraps the app's closure as the engine's handler.
fn handler<V: 'static>(f: impl Fn(&V, &mut Window, &mut App) + 'static) -> Option<OnChange<V>> {
    Some(Rc::new(f))
}

/// Applies the builder's settings in order.
fn edited<E>(element: E, edits: Vec<Edit<E>>) -> E {
    edits.into_iter().fold(element, |e, edit| edit(e))
}

/// The generic switch, controlled: shows `on`, reports the user's toggle. Renders [`ElasticSwitch`].
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    disabled: bool,
    on_change: Option<OnChange<bool>>,
    edits: Vec<Edit<ElasticSwitch>>,
}

impl Switch {
    /// A switch keyed `id` (unique among its siblings), showing `on`, no label: it hugs its track (with `.label`, a row that fills its column).
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            disabled: false,
            on_change: None,
            edits: vec![Box::new(|e| e.label(""))],
        }
    }

    /// Called with the new value when the user toggles it. Without it, a toggle springs back.
    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The label at the start of the row; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// The row's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SwitchMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SwitchTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// The tier it sits on: a container's inner tier (`tier.up()`) inside a card, sheet or popover
    /// (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.edits.push(Box::new(move |e| e.tier(tier)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = bind(
            self.id,
            self.on,
            self.on_change,
            |on, _, cx| ElasticSwitchState::new(*on, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticSwitch::new(&state), self.edits)
    }
}

/// The generic slider, controlled: shows `value` (0..=100 by 1 unless [`Slider::range`] and [`Slider::step`] say
/// otherwise), reports each change while the user drags or steps it. Renders [`ElasticSlider`]. The range and step
/// are read when it is first shown.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f32,
    range: (f32, f32, f32),
    on_change: Option<OnChange<f32>>,
    edits: Vec<Edit<ElasticSlider>>,
}

impl Slider {
    /// A slider keyed `id` (unique among its siblings), showing `value`, filling its column, no label.
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            // ElasticSliderState::new's range: a percentage.
            range: (0., 100., 1.),
            on_change: None,
            edits: vec![Box::new(|e| e.label(""))],
        }
    }

    /// The values `min..=max` (`max` above `min`).
    pub fn range(mut self, min: f32, max: f32) -> Self {
        (self.range.0, self.range.1) = (min, max);
        self
    }

    /// The step the value snaps to; `0` for none.
    pub fn step(mut self, step: f32) -> Self {
        self.range.2 = step;
        self
    }

    /// Called with the new value as the user moves it. Without it, the knob springs back on release.
    pub fn on_change(mut self, f: impl Fn(&f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The label above the track; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ElasticMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ElasticTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// The tier it sits on: a container's inner tier (`tier.up()`) inside a card, sheet or popover
    /// (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.edits.push(Box::new(move |e| e.tier(tier)));
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (min, max, step) = self.range;
        let state = bind(
            self.id,
            self.value,
            self.on_change,
            move |value, _, cx| ElasticSliderState::with_range(min, max, step, *value, cx),
            window,
            cx,
        );
        edited(ElasticSlider::new(&state), self.edits)
    }
}

/// The generic button: reports a click (pointer, tap, Space or Enter); shows the app's work [`Phase`]. Renders
/// [`ElasticButton`].
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    /// The app's icon; None: only the label ([`ElasticButton::label_only`]).
    icon: Option<Icon>,
    phase: Phase,
    disabled: bool,
    on_click: Option<OnChange<Phase>>,
    edits: Vec<Edit<ElasticButton>>,
}

impl Button {
    /// A filled button keyed `id` (unique among its siblings), labelled `label`, idle: the label alone, centred,
    /// hugging it. `.icon(…)` (or another icon setter) adds an icon.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            phase: Phase::Idle,
            disabled: false,
            on_click: None,
            edits: Vec::new(),
        }
    }

    /// Called when the user activates it.
    pub fn on_click(mut self, f: impl Fn(&ButtonClicked, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = handler(move |_: &Phase, window: &mut Window, cx: &mut App| {
            f(&ButtonClicked, window, cx)
        });
        self
    }

    /// The work phase to show: loading turns a spinner, done opens it into a tick. The app owns it.
    pub fn phase(mut self, phase: Phase) -> Self {
        self.phase = phase;
        self
    }

    /// The labels while loading and when done.
    pub fn phase_labels(
        mut self,
        loading: impl Into<SharedString>,
        done: impl Into<SharedString>,
    ) -> Self {
        let (loading, done) = (loading.into(), done.into());
        self.edits
            .push(Box::new(move |e| e.phase_labels(loading, done)));
        self
    }

    /// An icon before the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.edits.push(Box::new(move |e| e.icon(icon)));
        self
    }

    /// An icon after the label.
    pub fn trailing_icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.edits.push(Box::new(move |e| e.trailing_icon(icon)));
        self
    }

    /// Only an icon; the label names it for assistive tech.
    pub fn icon_only(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.edits.push(Box::new(move |e| e.icon_only(icon)));
        self
    }

    /// Only the `parallax-icons` icon `name`; the label names it for assistive tech.
    pub fn icon_only_named(mut self, name: &'static str) -> Self {
        self.icon = Some(Icon::Dot);
        self.edits.push(Box::new(move |e| e.icon_only_named(name)));
        self
    }

    /// The fill's look.
    pub fn variant(mut self, variant: Variant) -> Self {
        self.edits.push(Box::new(move |e| e.variant(variant)));
        self
    }

    /// Sizes for this instance, over the theme's and over `.size(..)`.
    pub fn metrics(mut self, metrics: ButtonMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The size row, the themed Button's [`ControlSize`](crate::ControlSize) (medium by default): small and large
    /// derive from the theme's metrics by its control-size table ([`ButtonMetrics::sized`]).
    pub fn size(mut self, size: crate::ControlSize) -> Self {
        self.edits.push(Box::new(move |e| e.size(size)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ButtonTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// The tier it sits on: a container's inner tier (`tier.up()`) inside a card, sheet or popover
    /// (docs/widgets-surface.md).
    pub fn tier(mut self, tier: crate::surface::SurfaceTier) -> Self {
        self.edits.push(Box::new(move |e| e.tier(tier)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Disabled: no pointer or keys, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The state's starting icon: the app's, or one never drawn (a label-only button has no icon slot).
        let icon = self.icon.unwrap_or(Icon::Dot);
        let state = bind(
            self.id,
            self.phase,
            self.on_click,
            move |_, _, cx| ElasticButtonState::new(icon, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        let button = match self.icon {
            Some(_) => ElasticButton::new(&state, self.label),
            None => ElasticButton::new(&state, self.label).label_only(),
        };
        edited(button, self.edits)
    }
}

/// The generic checkbox, controlled: shows `checked` (or the dash, with [`Checkbox::mixed`]), reports the user's
/// toggle. Renders [`ElasticCheckbox`].
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    value: Check,
    disabled: bool,
    on_change: Option<OnChange<Check>>,
    edits: Vec<Edit<ElasticCheckbox>>,
}

impl Checkbox {
    /// A checkbox keyed `id` (unique among its siblings), showing `checked`, no label: it hugs its box (with `.label`, a row that fills its column).
    pub fn new(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            id: id.into(),
            value: if checked { Check::On } else { Check::Off },
            disabled: false,
            on_change: None,
            edits: vec![Box::new(|e| e.label(""))],
        }
    }

    /// Called with the new value when the user toggles it (a click on the dash checks it, as Flutter's
    /// `tristate`). Without it, a toggle springs back.
    pub fn on_change(mut self, f: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(move |check: &Check, window: &mut Window, cx: &mut App| {
            f(&(*check == Check::On), window, cx)
        });
        self
    }

    /// Shows the dash (some of a set); `false` clears the dash (a dash cleared this way shows off).
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.value = match (mixed, self.value) {
            (true, _) => Check::Mixed,
            (false, Check::Mixed) => Check::Off,
            (false, value) => value,
        };
        self
    }

    /// The label after the box; empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// The row's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: CheckboxMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: CheckboxTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = bind(
            self.id,
            self.value,
            self.on_change,
            |value, _, cx| CheckboxState::checkbox(*value, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticCheckbox::new(&state), self.edits)
    }
}

/// The generic radio group, controlled: shows `chosen` (one of `labels`, or none yet), reports the user's choice.
/// Renders [`ElasticRadioGroup`]. The number of radios is read when the group is first shown.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    chosen: Option<usize>,
    labels: Vec<SharedString>,
    disabled: bool,
    on_change: Option<OnChange<Option<usize>>>,
    edits: Vec<Edit<ElasticRadioGroup>>,
}

impl RadioGroup {
    /// A group keyed `id` (unique among its siblings), one radio per label, showing `chosen`, filling its column.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: Option<usize>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            labels: labels.into_iter().map(Into::into).collect(),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the chosen index when the user chooses. Without it, a choice springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(
            move |chosen: &Option<usize>, window: &mut Window, cx: &mut App| {
                if let Some(i) = chosen {
                    f(i, window, cx);
                }
            },
        );
        self
    }

    /// The group's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: RadioMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: RadioTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.labels.len();
        let state = bind(
            self.id,
            self.chosen,
            self.on_change,
            move |chosen, _, cx| RadioState::radio(n, *chosen, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticRadioGroup::new(&state, self.labels), self.edits)
    }
}

/// The generic segmented control, controlled: shows segment `chosen`, reports the user's choice. Renders
/// [`ElasticSegmented`]. The number of segments is read when the control is first shown.
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    chosen: usize,
    labels: Vec<SharedString>,
    disabled: bool,
    on_change: Option<OnChange<usize>>,
    edits: Vec<Edit<ElasticSegmented>>,
}

impl Segmented {
    /// A control keyed `id` (unique among its siblings), one segment per label, showing `chosen`.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: usize,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            labels: labels.into_iter().map(Into::into).collect(),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the chosen index when the user chooses. Without it, a choice springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SegmentedMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SegmentedTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.labels.len();
        let state = bind(
            self.id,
            self.chosen,
            self.on_change,
            move |chosen, _, cx| SegmentedState::segmented(n, *chosen, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticSegmented::new(&state, self.labels), self.edits)
    }
}

/// The generic spin button (stepper), controlled: shows `value`, reports each step. Renders
/// [`ElasticSpinButton`]. The range and step are read when it is first shown.
#[derive(IntoElement)]
pub struct SpinButton {
    id: ElementId,
    value: i32,
    label: SharedString,
    range: (i32, i32, i32),
    disabled: bool,
    on_change: Option<OnChange<i32>>,
    edits: Vec<Edit<ElasticSpinButton>>,
}

impl SpinButton {
    /// A spin button keyed `id` (unique among its siblings), showing `value` in 0..=100 by 1, named `label` for the
    /// screen reader, as wide as the control.
    pub fn new(id: impl Into<ElementId>, value: i32, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value,
            label: label.into(),
            range: (0, 100, 1),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the new value at each step. Without it, a step springs back.
    pub fn on_change(mut self, f: impl Fn(&i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The values `min..=max`, by `step`.
    pub fn range(mut self, min: i32, max: i32, step: i32) -> Self {
        self.range = (min, max, step);
        self
    }

    /// The box's width, logical px; never narrower than the control ([`ElasticSpinButton::width`]).
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: SpinMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: SpinTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SpinButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (min, max, step) = self.range;
        let state = bind(
            self.id,
            self.value,
            self.on_change,
            move |value, _, cx| SpinState::spin_button(min, max, step, *value, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticSpinButton::new(&state, self.label), self.edits)
    }
}

// The text widgets: the app's text in, the person's edits out (Flutter's `TextEditingController`, applied as its
// `value` setter is: only while no IME composes).
impl Controlled for Editor {
    type Value = SharedString;
    type Event = TextFieldEvent;
    fn report(&self, event: &TextFieldEvent, passed: &SharedString) -> Option<SharedString> {
        match event {
            TextFieldEvent::Change => {
                (self.text() != passed.as_ref()).then(|| self.text().to_owned().into())
            }
            TextFieldEvent::Submit
            | TextFieldEvent::Select(_)
            | TextFieldEvent::Focus
            | TextFieldEvent::Blur => None,
        }
    }
    fn shown(&self) -> SharedString {
        self.text().to_owned().into()
    }
    fn held(&self) -> bool {
        // An IME's marked text is the person's until it commits: text set now would cut the composition short.
        self.composing()
    }
    fn show(&mut self, text: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        self.set_text(&text, window, cx);
    }
}

/// The generic text field, controlled: shows `text`, reports each edit (typing, the IME, paste, a clear). Renders
/// [`ElasticField`] around the crate's text editor. The app's text is applied when it differs from what the field
/// shows and no IME is composing (Flutter's `TextEditingController`): a field the app does not update springs back
/// after each edit, a transform (say, upper case) lands once the composition commits, and setting it moves the caret
/// to the end.
#[derive(IntoElement)]
pub struct TextField {
    id: ElementId,
    text: SharedString,
    placeholder: SharedString,
    helper: Option<SharedString>,
    error: Option<SharedString>,
    disabled: bool,
    on_change: Option<OnChange<SharedString>>,
    edits: Vec<Edit<ElasticField>>,
}

impl TextField {
    /// A field keyed `id` (unique among its siblings; also the editor's accessibility id), showing `text`, filling
    /// its column, no label.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            placeholder: SharedString::default(),
            helper: None,
            error: None,
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the whole text after each edit. Without it, an edit springs back.
    pub fn on_change(mut self, f: impl Fn(&SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The floating label (also the accessible name); empty for none.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// Shown, dimmed, while the field is empty. Read when it is first shown.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// The helper line under the field.
    pub fn helper(mut self, helper: impl Into<SharedString>) -> Self {
        self.helper = Some(helper.into());
        self
    }

    /// The error message: it takes the helper's place, sliding in; `None` slides it out.
    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.error = error;
        self
    }

    /// The field's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: FieldMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: FieldTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Invalid with no message of its own: the error look while `true` ([`ElasticField::invalid`]).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.edits.push(Box::new(move |e| e.invalid(invalid)));
        self
    }

    /// Whether the helper row's room is kept while no helper or error shows ([`ElasticField::reserve_helper`]).
    pub fn reserve_helper(mut self, reserve: bool) -> Self {
        self.edits
            .push(Box::new(move |e| e.reserve_helper(reserve)));
        self
    }
}

/// In a form row, as the elastic field ([`FormRow::field`](crate::layout::FormRow::field)).
impl crate::layout::FormControl for TextField {
    fn form_link(mut self, link: crate::layout::FormLink) -> Self {
        self.edits.push(Box::new(move |e| e.form_link(link)));
        self
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (name, placeholder) = (SharedString::from(self.id.to_string()), self.placeholder);
        let editor = bind(
            self.id.clone(),
            self.text,
            self.on_change,
            move |text, window, cx| {
                let mut editor = Editor::new(name, cx).placeholder(placeholder);
                editor.set_text(text, window, cx);
                editor
            },
            window,
            cx,
        );
        let field = beside(
            &self.id,
            "field",
            |cx| ElasticFieldState::new(editor, cx),
            window,
            cx,
        );
        field.update(cx, |f, cx| {
            f.disabled = self.disabled;
            f.helper = self.helper;
            if f.error != self.error {
                f.set_error(self.error, cx);
            }
        });
        edited(ElasticField::new(&field), self.edits)
    }
}

impl TextField {
    /// The generic search bar (the elastic search bar's field): keyed `id`, showing `text`, filling its column, a
    /// magnifier that morphs into a clear × as text arrives, no label. Clearing reports the empty text.
    pub fn search(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        let mut field = Self::new(id, text);
        field.edits.push(Box::new(|e| e.lead(Lead::Search)));
        field
    }
}

// The list widgets: the chosen option in, the person's choice out. A list still open keeps the person's highlight.
impl Controlled for SelectState {
    type Value = Option<usize>;
    type Event = SelectEvent;
    fn report(&self, event: &SelectEvent, passed: &Option<usize>) -> Option<Option<usize>> {
        let SelectEvent::Change(chosen) = event;
        (chosen != passed).then_some(*chosen)
    }
    fn shown(&self) -> Option<usize> {
        self.selected_index()
    }
    fn held(&self) -> bool {
        self.is_open()
    }
    fn show(&mut self, chosen: Option<usize>, _: &mut Window, cx: &mut Context<Self>) {
        self.set_selected_index(chosen, cx);
    }
}

impl Controlled for ComboboxState {
    type Value = Option<usize>;
    type Event = ComboboxEvent;
    fn report(&self, event: &ComboboxEvent, passed: &Option<usize>) -> Option<Option<usize>> {
        match event {
            ComboboxEvent::Change(chosen) => (chosen != passed).then_some(*chosen),
            ComboboxEvent::Query(_) => None,
        }
    }
    fn shown(&self) -> Option<usize> {
        self.selected_index()
    }
    fn held(&self) -> bool {
        self.is_open()
    }
    fn show(&mut self, chosen: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.set_selected_index(chosen, window, cx);
    }
}

/// The options of a select or combobox: one per label, the label its value.
fn options(labels: impl IntoIterator<Item = impl Into<SharedString>>) -> Vec<SelectItem> {
    labels.into_iter().map(SelectItem::new).collect()
}

/// The generic select, controlled: shows option `chosen` (one of `labels`, or none), reports the person's choice.
/// Renders [`ElasticSelect`]; its list opens in place, in a sheet or as the OS menu by [`Select::presentation`].
/// The options are read when it is first shown.
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    chosen: Option<usize>,
    items: Vec<SelectItem>,
    disabled: bool,
    on_change: Option<OnChange<Option<usize>>>,
    edits: Vec<Edit<ElasticSelect>>,
}

impl Select {
    /// A select keyed `id` (unique among its siblings), one option per label, showing `chosen`, filling its column.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: Option<usize>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            items: options(labels),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the chosen index when the person chooses. Without it, a choice springs back.
    pub fn on_change(
        mut self,
        f: impl Fn(&Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The floating label (also the list's name and the sheet's title).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// What shows beside the floated label while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        let placeholder = placeholder.into();
        self.edits
            .push(Box::new(move |e| e.placeholder(placeholder)));
        self
    }

    /// Where the open list shows ([`OverlayPresentation::Auto`] by default: see docs/widgets-adaptive.md).
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.edits
            .push(Box::new(move |e| e.presentation(presentation)));
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: ListMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The list's feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: ListTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Whether the helper row's room is kept while no helper or error shows ([`ElasticSelect::reserve_helper`]).
    pub fn reserve_helper(mut self, reserve: bool) -> Self {
        self.edits
            .push(Box::new(move |e| e.reserve_helper(reserve)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let items = self.items;
        let select = bind(
            self.id.clone(),
            self.chosen,
            self.on_change,
            move |chosen, _, cx| SelectState::new(items, *chosen, cx),
            window,
            cx,
        );
        let state = beside(
            &self.id,
            "select",
            |cx| ElasticSelectState::new(select, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticSelect::new(&state), self.edits)
    }
}

/// The generic combobox, controlled: shows option `chosen` (its label in the field), filters `labels` as the person
/// types, reports the person's choice (`None` when they empty the field). Renders [`ElasticCombobox`]; its list
/// opens under the field or in a sheet by [`Combobox::presentation`]. The options and placeholder are read when it is
/// first shown.
#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    chosen: Option<usize>,
    items: Vec<SelectItem>,
    placeholder: SharedString,
    disabled: bool,
    on_change: Option<OnChange<Option<usize>>>,
    edits: Vec<Edit<ElasticCombobox>>,
}

impl Combobox {
    /// A combobox keyed `id` (unique among its siblings; also its field's accessibility id), one option per label,
    /// showing `chosen`, 300 px wide (`.sizing(Width::Fill)` fills the column).
    pub fn new(
        id: impl Into<ElementId>,
        chosen: Option<usize>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            items: options(labels),
            placeholder: SharedString::default(),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the chosen index (or `None`) when the person chooses or clears. Without it, a choice springs back.
    pub fn on_change(
        mut self,
        f: impl Fn(&Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The floating label (also the sheet's title).
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        self.edits.push(Box::new(move |e| e.label(label)));
        self
    }

    /// Shown, dimmed, while the field is empty.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Where the open list shows ([`OverlayPresentation::Auto`] by default: see docs/widgets-adaptive.md).
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.edits
            .push(Box::new(move |e| e.presentation(presentation)));
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// How it takes its width, over its default (docs/widgets-fluid.md).
    pub fn sizing(mut self, width: crate::Width) -> Self {
        self.edits.push(Box::new(move |e| e.sizing(width)));
        self
    }

    /// The most it grows to while filling, logical px.
    pub fn max_w(mut self, max: f32) -> Self {
        self.edits.push(Box::new(move |e| e.max_w(max)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Combobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (items, placeholder) = (self.items, self.placeholder);
        let name = SharedString::from(self.id.to_string());
        let combo = bind(
            self.id.clone(),
            self.chosen,
            self.on_change,
            move |chosen, window, cx| {
                ComboboxState::new(
                    items,
                    *chosen,
                    move |cx| Editor::new(name, cx).placeholder(placeholder),
                    window,
                    cx,
                )
            },
            window,
            cx,
        );
        let state = beside(
            &self.id,
            "combobox",
            |cx| ElasticComboboxState::new(combo, cx),
            window,
            cx,
        );
        let field = state.read(cx).field.clone();
        field.update(cx, |f, _| f.disabled = self.disabled);
        edited(ElasticCombobox::new(&state), self.edits)
    }
}

// The choosing overlays (tabs, tab bar, menu): one model each behind `ElasticOverlay`, the chosen item in and out.
impl Controlled for OverlayState {
    type Value = usize;
    type Event = OverlayEvent;
    fn report(&self, event: &OverlayEvent, passed: &usize) -> Option<usize> {
        match event {
            OverlayEvent::Chosen(i) => (i != passed).then_some(*i),
            OverlayEvent::Opened(_) => None,
        }
    }
    fn shown(&self) -> usize {
        self.model.chosen()
    }
    fn held(&self) -> bool {
        // An open menu is the person choosing: a pick from the app now would close it under them.
        self.held() || self.model.open()
    }
    fn show(&mut self, chosen: usize, _: &mut Window, cx: &mut Context<Self>) {
        let t = self.clock.now();
        self.model.apply(Timed {
            t,
            input: OverlayInput::Pick(chosen),
        });
        cx.notify();
    }
}

/// The most items a choosing overlay holds: its models keep one tween per item in arrays of 8.
const OVERLAY_ITEMS: usize = 8;

/// A choosing overlay's state for `labels`, at rest on `chosen`: what the builders below keep under their id.
fn choosing(
    body: Body,
    labels: Vec<SharedString>,
    title: SharedString,
    cx: &mut Context<OverlayState>,
) -> OverlayState {
    let mut state = OverlayState::new(OverlayKind::Tabs, cx);
    state.model = OverlayModel {
        time: state.clock.now(),
        body,
    };
    state.content = Content {
        title,
        lines: Vec::new(),
        items: labels,
        action: SharedString::default(),
    };
    state
}

/// The generic tabs, controlled: show tab `chosen` of `labels` (at most 8), report the person's choice. Renders the
/// elastic tabs ([`ElasticOverlay`]): the indicator travels and stretches between tabs and each tab's panel (its art
/// swatch and its `copy` line) swaps in. The labels are read when it is first shown.
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    chosen: usize,
    labels: Vec<SharedString>,
    copy: Vec<SharedString>,
    metrics: Option<TabsMetrics>,
    tuning: Option<TabsTuning>,
    disabled: bool,
    on_change: Option<OnChange<usize>>,
}

impl Tabs {
    /// Tabs keyed `id` (unique among its siblings), one per label, showing `chosen`.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: usize,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            labels: labels
                .into_iter()
                .map(Into::into)
                .take(OVERLAY_ITEMS)
                .collect(),
            copy: Vec::new(),
            metrics: None,
            tuning: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Called with the chosen index when the person chooses. Without it, a choice springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// One line under each tab's art, in tab order.
    pub fn copy(mut self, copy: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.copy = copy.into_iter().map(Into::into).collect();
        self
    }

    /// Sizes for this instance, over the theme's (the tab count is the labels').
    pub fn metrics(mut self, metrics: TabsMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: TabsTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.labels.len().max(1);
        // The theme's, with as many tabs as labels; each tab as wide as `frame_w` less the padding allows, to a
        // multiple of 8 (TabsMetrics::tab_w's rule: 96 for three in 300), unless the app sized them.
        let metrics = self.metrics.unwrap_or_else(|| {
            let m = cx.theme().parts.tabs.metrics;
            TabsMetrics {
                tab_w: ((m.frame_w - 2. * m.pad) / n as f32 / 8.).floor() * 8.,
                ..m
            }
        });
        let metrics = TabsMetrics {
            items: n,
            ..metrics
        };
        let labels = self.labels;
        let state = bind(
            self.id,
            self.chosen,
            self.on_change,
            move |chosen: &usize, _, cx| {
                let tab = (*chosen).min(n - 1);
                choosing(
                    Body::Tabs(TabsModel::sized(metrics, tab)),
                    labels,
                    "".into(),
                    cx,
                )
            },
            window,
            cx,
        );
        state.update(cx, |s, _| {
            s.disabled = self.disabled;
            s.content.lines = self.copy;
        });
        let overlay = ElasticOverlay::new(&state).metrics(metrics).without_hint();
        match self.tuning {
            Some(tuning) => overlay.tuning(tuning),
            None => overlay,
        }
    }
}

/// The generic tab bar, controlled: shows destination `chosen` of `labels` (at most 8), reports the person's
/// choice. Renders the elastic tab bar ([`ElasticOverlay`]): a capsule indicator travels between columns. The labels
/// are read when it is first shown.
#[derive(IntoElement)]
pub struct TabBar {
    id: ElementId,
    chosen: usize,
    labels: Vec<SharedString>,
    metrics: Option<TabBarMetrics>,
    tuning: Option<TabBarTuning>,
    disabled: bool,
    on_change: Option<OnChange<usize>>,
}

impl TabBar {
    /// A tab bar keyed `id` (unique among its siblings), one destination per label, showing `chosen`.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: usize,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            labels: labels
                .into_iter()
                .map(Into::into)
                .take(OVERLAY_ITEMS)
                .collect(),
            metrics: None,
            tuning: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Called with the chosen index when the person chooses. Without it, a choice springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// Sizes for this instance, over the theme's (the destination count is the labels').
    pub fn metrics(mut self, metrics: TabBarMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: TabBarTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for TabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.labels.len().max(1);
        // The bar is `items` columns wide (TabBarMetrics::bar_w), so it grows with the labels.
        let metrics = TabBarMetrics {
            items: n,
            ..self.metrics.unwrap_or(cx.theme().parts.tab_bar.metrics)
        };
        let labels = self.labels;
        let state = bind(
            self.id,
            self.chosen,
            self.on_change,
            move |chosen: &usize, _, cx| {
                let tab = (*chosen).min(n - 1);
                choosing(Body::TabBar(TabBarModel::new(tab)), labels, "".into(), cx)
            },
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        let overlay = ElasticOverlay::new(&state).metrics(metrics).without_hint();
        match self.tuning {
            Some(tuning) => overlay.tuning(tuning),
            None => overlay,
        }
    }
}

/// The generic menu, controlled: a trigger showing row `chosen` of `labels` (at most 8) that opens the rows; reports
/// the person's choice. Renders the elastic menu ([`ElasticOverlay`]): the surface grows from the trigger, one
/// highlight travels; by [`Menu::presentation`] the rows open in place, in a sheet or as the OS menu. The labels
/// and title are read when it is first shown.
#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    chosen: usize,
    labels: Vec<SharedString>,
    title: SharedString,
    presentation: OverlayPresentation,
    metrics: Option<MenuMetrics>,
    tuning: Option<MenuTuning>,
    disabled: bool,
    on_change: Option<OnChange<usize>>,
}

impl Menu {
    /// A menu keyed `id` (unique among its siblings), one row per label, showing `chosen`.
    pub fn new(
        id: impl Into<ElementId>,
        chosen: usize,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            chosen,
            labels: labels
                .into_iter()
                .map(Into::into)
                .take(OVERLAY_ITEMS)
                .collect(),
            title: SharedString::default(),
            presentation: OverlayPresentation::Auto,
            metrics: None,
            tuning: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Called with the chosen row when the person chooses. Without it, a choice springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The menu's name: its accessible label, a sheet's title and the native menu's name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Where the rows open ([`OverlayPresentation::Auto`] by default: see docs/widgets-adaptive.md).
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Sizes for this instance, over the theme's (the row count is the labels').
    pub fn metrics(mut self, metrics: MenuMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: MenuTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.labels.len().max(1);
        // The surface holds `items` rows (MenuMetrics::panel_h), so it grows with the labels.
        let metrics = MenuMetrics {
            items: n,
            ..self.metrics.unwrap_or(cx.theme().parts.menu.metrics)
        };
        let (labels, title) = (self.labels, self.title.clone());
        let state = bind(
            self.id,
            self.chosen,
            self.on_change,
            move |chosen: &usize, _, cx| {
                let row = (*chosen).min(n - 1);
                choosing(Body::Menu(MenuModel::closed_on(row)), labels, title, cx)
            },
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        let overlay = ElasticOverlay::new(&state)
            .metrics(metrics)
            .label(self.title)
            .presentation(self.presentation)
            .without_hint();
        match self.tuning {
            Some(tuning) => overlay.tuning(tuning),
            None => overlay,
        }
    }
}

impl Controlled for GroupState {
    type Value = u8;
    type Event = Changed<Chosen>;
    fn report(&self, event: &Changed<Chosen>, passed: &u8) -> Option<u8> {
        match self.model.mode {
            // An action holds nothing, so every press reports the pressed button's bit (the cursor moves to it).
            Mode::Action => Some(1 << self.model.cursor),
            Mode::Single | Mode::Multiple => (event.0.mask != *passed).then_some(event.0.mask),
        }
    }
    fn shown(&self) -> u8 {
        self.value().mask
    }
    fn held(&self) -> bool {
        self.model.held()
    }
    fn show(&mut self, mask: u8, _: &mut Window, cx: &mut Context<Self>) {
        let t = self.clock.now();
        self.model.set_mask(mask, t);
        cx.notify();
    }
}

/// The generic button group, controlled: shows which of `labels` (at most 8) are on as a bit mask (bit i = button
/// i), reports the person's changes. [`Mode::Single`] keeps one on (a radio row), [`Mode::Multiple`] toggles each;
/// in [`Mode::Action`] the buttons hold nothing (pass mask 0) and every press reports the pressed button's bit
/// (`1 << i`), even the same button twice. Renders [`ElasticButtonGroup`]. The mode and labels are read when it is first shown.
#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    mode: Mode,
    mask: u8,
    labels: Vec<SharedString>,
    disabled: bool,
    on_change: Option<OnChange<u8>>,
    edits: Vec<Edit<ElasticButtonGroup>>,
}

impl ButtonGroup {
    /// A group keyed `id` (unique among its siblings), one button per label, in `mode`, with the buttons of `mask` on.
    pub fn new(
        id: impl Into<ElementId>,
        mode: Mode,
        mask: u8,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            mode,
            mask,
            labels: labels.into_iter().map(Into::into).collect(),
            disabled: false,
            on_change: None,
            edits: Vec::new(),
        }
    }

    /// Called with the new mask when the person turns a button on or off. Without it, a change springs back.
    pub fn on_change(mut self, f: impl Fn(&u8, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The group's width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.edits.push(Box::new(move |e| e.width(width)));
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: GroupMetrics) -> Self {
        self.edits.push(Box::new(move |e| e.metrics(metrics)));
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: GroupTuning) -> Self {
        self.edits.push(Box::new(move |e| e.tuning(tuning)));
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (n, mode) = (self.labels.len(), self.mode);
        let state = bind(
            self.id,
            self.mask,
            self.on_change,
            move |mask, _, cx| GroupState::button_group(n, mode, *mask, cx),
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        edited(ElasticButtonGroup::new(&state, self.labels), self.edits)
    }
}

impl Controlled for CarouselState {
    type Value = usize;
    type Event = CarouselEvent;
    fn report(&self, event: &CarouselEvent, passed: &usize) -> Option<usize> {
        let CarouselEvent::PageChanged(page) = event;
        (page != passed).then_some(*page)
    }
    fn shown(&self) -> usize {
        self.page()
    }
    fn held(&self) -> bool {
        self.dragging()
    }
    fn show(&mut self, page: usize, _: &mut Window, cx: &mut Context<Self>) {
        let snap = CarouselMotion::from_theme(&cx.theme().motion).snap;
        self.scroll_to(page, snap, cx);
    }
}

/// The generic carousel, controlled: shows page `page` of its children, reports the page the person swipes, drags
/// or keys to. Renders [`Pages`] (the crate's `Carousel`) over a state it keeps under `id`.
#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    page: usize,
    on_change: Option<OnChange<usize>>,
    pages: Vec<AnyElement>,
    spacing: Option<Pixels>,
    label: Option<SharedString>,
}

impl Carousel {
    /// A carousel keyed `id` (unique among its siblings), showing `page`.
    pub fn new(id: impl Into<ElementId>, page: usize) -> Self {
        Self {
            id: id.into(),
            page,
            on_change: None,
            pages: Vec::new(),
            spacing: None,
            label: None,
        }
    }

    /// Called with the new page when the person moves it. Without it, a swipe springs back.
    pub fn on_change(mut self, f: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The gap between pages.
    pub fn spacing(mut self, spacing: Pixels) -> Self {
        self.spacing = Some(spacing);
        self
    }

    /// The carousel's accessible name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl ParentElement for Carousel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.pages.extend(elements);
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = bind(
            self.id.clone(),
            self.page,
            self.on_change,
            |page, _, cx| {
                let mut state = CarouselState::new(cx);
                let snap = CarouselMotion::from_theme(&cx.theme().motion).snap;
                state.scroll_to(*page, snap, cx);
                state
            },
            window,
            cx,
        );
        let pages = Pages::new(self.id, &state).children(self.pages);
        let pages = match self.spacing {
            Some(spacing) => pages.spacing(spacing),
            None => pages,
        };
        match self.label {
            Some(label) => pages.accessibility_label(label),
            None => pages,
        }
    }
}

type DateState = PickerState<DatePickerModel>;

impl Controlled for DateState {
    type Value = Option<Date>;
    type Event = PickerChanged;
    fn report(&self, _: &PickerChanged, passed: &Option<Date>) -> Option<Option<Date>> {
        let date = self.model.calendar.selected;
        (date != *passed).then_some(date)
    }
    fn shown(&self) -> Option<Date> {
        self.model.calendar.selected
    }
    fn held(&self) -> bool {
        // The calendar is open: the person is choosing.
        self.model.open
    }
    fn show(&mut self, date: Option<Date>, _: &mut Window, cx: &mut Context<Self>) {
        let t = self.clock.now();
        self.model.set_date(date, t);
        cx.notify();
    }
}

/// The generic date picker, controlled: shows `date` (or none), reports the day the person picks or types. Renders
/// the elastic date picker ([`Picker`]): the field morphs into the calendar.
#[derive(IntoElement)]
pub struct DatePicker {
    id: ElementId,
    date: Option<Date>,
    width: f32,
    label: SharedString,
    metrics: Option<DatePickerMetrics>,
    tuning: Option<DatePickerTuning>,
    disabled: bool,
    today: Option<Date>,
    on_change: Option<OnChange<Option<Date>>>,
}

impl DatePicker {
    /// A date picker keyed `id` (unique among its siblings), showing `date`, 300 px wide.
    pub fn new(id: impl Into<ElementId>, date: Option<Date>) -> Self {
        Self {
            id: id.into(),
            date,
            // The other generic fields' width.
            width: 300.,
            label: SharedString::default(),
            metrics: None,
            tuning: None,
            disabled: false,
            today: None,
            on_change: None,
        }
    }

    /// Pins the day the calendar calls today (and opens on when empty); by default the system's current day.
    pub fn today(mut self, today: Date) -> Self {
        self.today = Some(today);
        self
    }

    /// Called with the new date when the person picks or types one. Without it, a pick springs back.
    pub fn on_change(mut self, f: impl Fn(&Option<Date>, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = handler(f);
        self
    }

    /// The accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The width, logical px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Sizes for this instance, over the theme's.
    pub fn metrics(mut self, metrics: DatePickerMetrics) -> Self {
        self.metrics = Some(metrics);
        self
    }

    /// The feel for this instance, over the theme's.
    pub fn tuning(mut self, tuning: DatePickerTuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// Disabled: no input, muted colours.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for DatePicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let today = self.today.unwrap_or_else(crate::calendar::today);
        let state = bind(
            self.id,
            self.date,
            self.on_change,
            |date, _, cx| {
                let tuning = cx.theme().parts.pickers.date_picker.tuning;
                let mut state = PickerState::new(DatePickerModel::on(tuning, 0., today), cx);
                let now = state.clock.now();
                state.model.set_date(*date, now);
                state
            },
            window,
            cx,
        );
        state.update(cx, |s, _| s.disabled = self.disabled);
        let picker = Picker::new(&state, self.width).label(self.label);
        let picker = match self.metrics {
            Some(metrics) => picker.metrics(metrics),
            None => picker,
        };
        match self.tuning {
            Some(tuning) => picker.tuning(tuning),
            None => picker,
        }
    }
}
