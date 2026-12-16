// Ported from longbridge/gpui-kit crates/base/src/color_picker.rs @ 57db94a. Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE.
//
// Kept: `parse_hex` and `hex_string`, a state that owns the value and keeps its hex field and sliders in step with
// it (the sliders' own changes are not written back to them, so a drag is never fought), `ColorPickerEvent`, the
// swatch (selected state, named by its hex). Dropped: the controlled open state, the trigger root and its
// Enter/Escape keys (an app shows the picker inline, in a `Popover` or in a `Dialog`), the active panel, the preview
// while a swatch is hovered, `Option` values (a picker always holds a colour), the `regex` pattern on the field.
// Changed: HSB instead of HSLA sliders (React Aria's area works in HSB), with a saturation × brightness area, a hue
// and an optional alpha slider; the swatches are one list box (React Aria's `ColorSwatchPicker`) instead of radios;
// the field takes `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa` and ignores other text until it loses focus or submits,
// then shows the value again. Added: themed look, part and state styles, thumb motion, keys, touch, screen readers.
//
// Also ported, each marked where it lands:
// - adobe/react-spectrum @ 0621b6d: packages/react-stately/src/color/Color.ts (HSB channel ranges, `HSBColor.toRGB`,
//   `RGBColor.toHSB`, `toFixedNumber`), useColorAreaState.ts (`setColorFromPoint`, `getThumbPosition`, increments),
//   packages/react-aria/src/color/useColorArea.ts (keys, value text), useColorSlider.ts (channel names),
//   packages/react-aria/intl/color/en-US.json and packages/react-stately/intl/color/en-US.json (strings),
//   packages/react-aria-components/src/ColorSwatchPicker.tsx (a list box of swatches). Copyright 2020 Adobe.
//   Apache-2.0, see third_party/react-aria/LICENSE.

//! A colour picker: a saturation × brightness area, a hue slider, an optional alpha slider, a hex field and a row of
//! swatches, by keyboard, pointer, touch and screen reader. See docs/widgets-color-picker.md.

use crate::i18n::{Text, text};
use gpui::{
    AccessibleAction, App, AppContext as _, Bounds, Context, Div, Empty, Entity, EntityId,
    EventEmitter, FocusHandle, Hsla, InteractiveElement, IntoElement, KeyDownEvent, Keystroke,
    MouseButton, Orientation, ParentElement, Pixels, Point, Render, RenderOnce, Rgba, Role,
    SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Subscription,
    TouchDragEvent, Window, accesskit::ActionData, canvas, div, linear_color_stop, linear_gradient,
    prelude::FluentBuilder as _, px, relative, transparent_black,
};
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, Customize, LayoutDirection, MotionTokens, Slider, SliderEvent, SliderPart,
    SliderState, State, StyleSheet,
    a11y_disabled::A11yDisabledExt as _,
    part_draw::{ring_band, ring_style},
    part_style::{Pointer, PointerStyle, apply_part, bare, ring_and_press},
    pointer::Holder,
    roving::{self, Arrows, Slot},
    slider::snap_to_step,
    text_field::{Editing, TextField, TextFieldEvent},
    toggle_control::{Hold, ThumbMotion, TouchStep, touch_drag_layer},
};

/// Parses `#rgb`, `#rgba`, `#rrggbb`, and `#rrggbbaa`, with or without the `#`, into 0–255 channels and alpha.
fn parse_hex(value: &str) -> Option<([u8; 3], f32)> {
    let value = value.strip_prefix('#').unwrap_or(value);
    // `from_str_radix` accepts a leading sign, so reject anything that is not
    // purely hexadecimal before slicing components out of it.
    if !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }

    let (width, has_alpha) = match value.len() {
        3 => (1, false),
        4 => (1, true),
        6 => (2, false),
        8 => (2, true),
        _ => return None,
    };

    let component = |index: usize| {
        let start = index * width;
        let raw = u8::from_str_radix(value.get(start..start + width)?, 16).ok()?;
        // A single digit repeats itself rather than scaling, so `#fff` is white.
        Some(if width == 1 { raw * 0x11 } else { raw })
    };

    let alpha = if has_alpha {
        f32::from(component(3)?) / 255.
    } else {
        1.
    };
    Some(([component(0)?, component(1)?, component(2)?], alpha))
}

/// Formats channels as `#RRGGBB`, or `#RRGGBBAA` when translucent.
fn hex_string([r, g, b]: [u8; 3], alpha: f32) -> String {
    match byte(alpha) {
        255 => format!("#{r:02X}{g:02X}{b:02X}"),
        a => format!("#{r:02X}{g:02X}{b:02X}{a:02X}"),
    }
}

/// The one rule from a 0–1 channel to 8 bits: clamped, then the nearest of the 256 steps (Chromium's
/// `SkScalarRoundToInt(255 * c)`, which the macOS colour panel's own fields show).
fn byte(value: f32) -> u8 {
    (value.clamp(0., 1.) * 255.).round() as u8
}

/// A colour as 8-bit red, green, blue and alpha (`byte`'s rounding): what every OS colour picker takes.
pub fn to_rgba8(color: Hsla) -> [u8; 4] {
    let rgba = Rgba::from(color);
    [rgba.r, rgba.g, rgba.b, rgba.a].map(byte)
}

/// 8-bit red, green, blue and alpha as a colour.
pub fn from_rgba8(channels: [u8; 4]) -> Hsla {
    let [r, g, b, a] = channels.map(|c| f32::from(c) / 255.);
    Rgba { r, g, b, a }.into()
}

/// A colour as `#RRGGBB`, or `#RRGGBBAA` when translucent (the picker's hex field).
pub fn to_hex(color: Hsla) -> String {
    let [r, g, b, a] = to_rgba8(color);
    hex_string([r, g, b], f32::from(a) / 255.)
}

/// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, with or without the `#`, as a colour; `None` for other text.
pub fn from_hex(text: &str) -> Option<Hsla> {
    let ([r, g, b], alpha) = parse_hex(text)?;
    Some(from_rgba8([r, g, b, byte(alpha)]))
}

/// React Aria's `toFixedNumber(value, 2)`: sheds the noise a conversion picks up (75, not 74.99999).
fn fixed(value: f32) -> f32 {
    (value * 100.).round() / 100.
}

/// A colour as the picker edits it, in React Aria's HSB ranges: hue in degrees (0 to 360), saturation and brightness
/// in percent, alpha from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hsb {
    hue: f32,
    saturation: f32,
    brightness: f32,
    alpha: f32,
}

impl Hsb {
    /// React Aria's `HSBColor.toRGB`: 0–255 channels.
    fn rgb(self) -> [u8; 3] {
        let (s, v) = (self.saturation / 100., self.brightness / 100.);
        let channel = |n: f32| {
            let k = (n + self.hue / 60.) % 6.;
            byte(v - s * v * k.min(4. - k).clamp(0., 1.))
        };
        [channel(5.), channel(3.), channel(1.)]
    }

    /// React Aria's `RGBColor.toHSB`. A grey has no hue and black no saturation: those keep `keep`'s, so a picker
    /// dragged to black and back is still the hue it was.
    fn from_rgb([r, g, b]: [u8; 3], alpha: f32, keep: Hsb) -> Self {
        let [r, g, b] = [r, g, b].map(|c| f32::from(c) / 255.);
        let max = r.max(g).max(b);
        let chroma = max - r.min(g).min(b);
        let hue = match chroma {
            0. => keep.hue / 360.,
            _ if max == r => ((g - b) / chroma + if g < b { 6. } else { 0. }) / 6.,
            _ if max == g => ((b - r) / chroma + 2.) / 6.,
            _ => ((r - g) / chroma + 4.) / 6.,
        };
        let saturation = match max {
            0. => keep.saturation / 100.,
            _ => chroma / max,
        };
        Hsb {
            hue: fixed(hue * 360.),
            saturation: fixed(saturation * 100.),
            brightness: fixed(max * 100.),
            alpha: alpha.clamp(0., 1.),
        }
    }

    fn of_hsla(color: Hsla, keep: Hsb) -> Self {
        let [r, g, b, _] = to_rgba8(color);
        Hsb::from_rgb([r, g, b], Rgba::from(color).a, keep)
    }

    fn hsla(self) -> Hsla {
        let [r, g, b] = self.rgb().map(|c| f32::from(c) / 255.);
        Rgba {
            r,
            g,
            b,
            a: self.alpha,
        }
        .into()
    }

    fn hex(self) -> String {
        hex_string(self.rgb(), self.alpha)
    }

    /// The colour at full saturation and brightness: the area's background.
    fn pure_hue(hue: f32) -> Hsla {
        Hsb {
            hue,
            saturation: 100.,
            brightness: 100.,
            alpha: 1.,
        }
        .hsla()
    }

    fn channel(self, channel: AreaChannel) -> f32 {
        match channel {
            AreaChannel::Saturation => self.saturation,
            AreaChannel::Brightness => self.brightness,
        }
    }

    fn with(mut self, channel: AreaChannel, value: f32) -> Self {
        match channel {
            AreaChannel::Saturation => self.saturation = value,
            AreaChannel::Brightness => self.brightness = value,
        }
        self
    }
}

/// The area's two channels: saturation along x, brightness along y.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AreaChannel {
    Saturation,
    Brightness,
}

/// React Aria's HSB ranges for the area's channels: 0 to 100 percent, a step of 1, a page of 10.
const AREA_MAX: f32 = 100.;
const AREA_STEP: f32 = 1.;
const AREA_PAGE: f32 = 10.;

impl AreaChannel {
    /// React Aria's channel name (react-stately's en-US strings).
    fn name(self) -> &'static str {
        match self {
            AreaChannel::Saturation => "Saturation",
            AreaChannel::Brightness => "Brightness",
        }
    }

    fn other(self) -> Self {
        match self {
            AreaChannel::Saturation => AreaChannel::Brightness,
            AreaChannel::Brightness => AreaChannel::Saturation,
        }
    }

    fn orientation(self) -> Orientation {
        match self {
            AreaChannel::Saturation => Orientation::Horizontal,
            AreaChannel::Brightness => Orientation::Vertical,
        }
    }

    fn index(self) -> usize {
        match self {
            AreaChannel::Saturation => 0,
            AreaChannel::Brightness => 1,
        }
    }
}

/// How far an area key moves: an arrow steps (a page with Shift, React Aria's `useMove`), Page Up/Down, Home and End
/// always page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AreaStep {
    Arrow,
    Page,
}

/// Whether a key's direction flips in right to left: the x axis (saturation) mirrors, the y axis does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AreaRtl {
    Mirrored,
    Fixed,
}

/// React Aria's `useColorArea` keys: (key, channel, direction, step, right to left). Add a key with a row.
const AREA_KEYS: [(&str, AreaChannel, f32, AreaStep, AreaRtl); 8] = [
    (
        "right",
        AreaChannel::Saturation,
        1.,
        AreaStep::Arrow,
        AreaRtl::Mirrored,
    ),
    (
        "left",
        AreaChannel::Saturation,
        -1.,
        AreaStep::Arrow,
        AreaRtl::Mirrored,
    ),
    (
        "up",
        AreaChannel::Brightness,
        1.,
        AreaStep::Arrow,
        AreaRtl::Fixed,
    ),
    (
        "down",
        AreaChannel::Brightness,
        -1.,
        AreaStep::Arrow,
        AreaRtl::Fixed,
    ),
    (
        "pageup",
        AreaChannel::Brightness,
        1.,
        AreaStep::Page,
        AreaRtl::Fixed,
    ),
    (
        "pagedown",
        AreaChannel::Brightness,
        -1.,
        AreaStep::Page,
        AreaRtl::Fixed,
    ),
    (
        "home",
        AreaChannel::Saturation,
        -1.,
        AreaStep::Page,
        AreaRtl::Mirrored,
    ),
    (
        "end",
        AreaChannel::Saturation,
        1.,
        AreaStep::Page,
        AreaRtl::Mirrored,
    ),
];

/// The channel `keystroke` moves on the area and by how much, or `None` for another key or a modifier but Shift.
fn area_key(keystroke: &Keystroke, rtl: bool) -> Option<(AreaChannel, f32)> {
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
        return None;
    }
    let (_, channel, direction, step, mirrored) = AREA_KEYS
        .iter()
        .find(|(key, ..)| *key == keystroke.key.as_str())?;
    let flip = match (mirrored, rtl) {
        (AreaRtl::Mirrored, true) => -1.,
        (AreaRtl::Mirrored, false) | (AreaRtl::Fixed, _) => 1.,
    };
    let amount = match (step, modifiers.shift) {
        (AreaStep::Page, _) | (AreaStep::Arrow, true) => AREA_PAGE,
        (AreaStep::Arrow, false) => AREA_STEP,
    };
    Some((*channel, direction * flip * amount))
}

/// React Aria's `valueChangedViaKeyboard`: a channel's value text names all three channels until a key or screen
/// reader step, then only the stepped channel (the other is unchanged, so not read again).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spoken {
    All,
    Stepped,
}

/// React Aria's `aria-valuetext` of an area channel (`colorNameAndValue`, its colour name left out).
fn area_value_text(color: Hsb, channel: AreaChannel, spoken: Spoken) -> SharedString {
    let percent =
        |channel: AreaChannel| format!("{}: {}%", channel.name(), color.channel(channel).round());
    match spoken {
        Spoken::Stepped => percent(channel).into(),
        Spoken::All => format!(
            "{}, {}, Hue: {}°",
            percent(channel),
            percent(channel.other()),
            color.hue.round()
        )
        .into(),
    }
}

/// Who wrote the hex field's text last: the user typing (left as typed while it is focused), or the picker (the
/// value's hex).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HexText {
    Typed,
    Shown,
}

/// What a [`ColorPickerState`] tells its app.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum ColorPickerEvent {
    /// The value changed: while the area or a slider is dragged, a swatch is chosen, a key or screen reader steps, or
    /// a valid hex is typed.
    Change(Hsla),
    /// A change is done: the area or a slider let go, a swatch chosen, a key or screen reader step, the hex field
    /// submitted or left (React Aria's `onChangeEnd`): commit or record an undo step here.
    Release(Hsla),
}

/// A colour picker's value and the parts that edit it: its hue and alpha sliders and its hex field (entities of their
/// own), and the area's pointer and screen reader state. Show it with [`ColorPicker`].
pub struct ColorPickerState {
    id: SharedString,
    color: Hsb,
    hue: Entity<SliderState>,
    alpha: Entity<SliderState>,
    hex: Entity<TextField>,
    hex_text: HexText,
    /// The area's bounds when last drawn: pointer positions map through them.
    bounds: Bounds<Pixels>,
    hold: Hold<()>,
    /// The area channel that is the Tab stop: the one a key last moved (React Aria's `focusedInput`).
    focused: AreaChannel,
    spoken: Spoken,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<ColorPickerEvent> for ColorPickerState {}

impl ColorPickerState {
    /// A picker on opaque white whose nodes are named after `id`: `<id>-area`, `<id>-saturation`,
    /// `<id>-brightness`, `<id>-hue`, `<id>-alpha`, `<id>-hex`, `<id>-swatches`, `<id>-swatch-<n>`.
    pub fn new(id: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        let id = id.into();
        let color = Hsb {
            hue: 0.,
            saturation: 0.,
            brightness: 100.,
            alpha: 1.,
        };
        let hue = cx.new(|_| SliderState::new().min(0.).max(360.).step(1.));
        let alpha = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(1.)
                .default_value(100.)
        });
        let hex = cx.new(|cx| {
            TextField::new(format!("{id}-hex"), cx)
                .label(text(Text::Hex))
                .max_length(9)
        });
        let subscriptions = [
            cx.subscribe(&hue, |this, _, event: &SliderEvent, cx| {
                this.slid(event, |color, hue| Hsb { hue, ..color }, cx)
            }),
            cx.subscribe(&alpha, |this, _, event: &SliderEvent, cx| {
                this.slid(
                    event,
                    |color, alpha| Hsb {
                        alpha: alpha / 100.,
                        ..color
                    },
                    cx,
                )
            }),
            cx.subscribe(&hex, |this, field, event: &TextFieldEvent, cx| {
                let parsed = parse_hex(field.read(cx).text());
                this.typed(event, parsed, cx)
            }),
        ];
        Self {
            id,
            color,
            hue,
            alpha,
            hex,
            hex_text: HexText::Shown,
            bounds: Bounds::default(),
            hold: Hold::Idle,
            focused: AreaChannel::Saturation,
            spoken: Spoken::All,
            _subscriptions: subscriptions,
        }
    }

    /// Sets the starting value.
    pub fn default_value(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Hsb::of_hsla(color.into(), self.color);
        self
    }

    /// The value.
    pub fn value(&self) -> Hsla {
        self.color.hsla()
    }

    /// The value as `#RRGGBB`, or `#RRGGBBAA` when translucent.
    pub fn hex(&self) -> SharedString {
        self.color.hex().into()
    }

    /// Sets the value (no event: the app made it).
    pub fn set_value(&mut self, color: impl Into<Hsla>, cx: &mut Context<Self>) {
        self.show(Hsb::of_hsla(color.into(), self.color), Spoken::All, cx);
    }

    /// Takes `color` and shows it in every part but the one that made it: a slider's own change is not written back,
    /// the hex field shows it on the next frame (it needs the window).
    fn show(&mut self, color: Hsb, spoken: Spoken, cx: &mut Context<Self>) {
        self.color = color;
        self.spoken = spoken;
        self.hex_text = HexText::Shown;
        cx.notify();
    }

    /// Takes `color` from the user and tells the app.
    fn change(&mut self, color: Hsb, spoken: Spoken, cx: &mut Context<Self>) {
        self.show(color, spoken, cx);
        cx.emit(ColorPickerEvent::Change(self.value()));
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        cx.emit(ColorPickerEvent::Release(self.value()));
    }

    /// A slider's event: `apply` puts its value into the colour.
    fn slid(
        &mut self,
        event: &SliderEvent,
        apply: impl Fn(Hsb, f32) -> Hsb,
        cx: &mut Context<Self>,
    ) {
        match event {
            SliderEvent::Change(value) => {
                self.change(apply(self.color, value.end()), Spoken::All, cx)
            }
            SliderEvent::Release(_) => self.release(cx),
            SliderEvent::Start(_) => {}
        }
    }

    /// The hex field's event, with its text parsed: a valid hex while typing changes the value; the text stays as
    /// typed until the field submits or loses focus, then shows the value's hex again (a release if it was typed).
    fn typed(
        &mut self,
        event: &TextFieldEvent,
        parsed: Option<([u8; 3], f32)>,
        cx: &mut Context<Self>,
    ) {
        match event {
            TextFieldEvent::Change => {
                if let Some((rgb, alpha)) = parsed {
                    self.change(Hsb::from_rgb(rgb, alpha, self.color), Spoken::All, cx);
                }
                self.hex_text = HexText::Typed;
            }
            TextFieldEvent::Submit | TextFieldEvent::Blur => {
                if self.hex_text == HexText::Typed {
                    self.release(cx);
                }
                self.hex_text = HexText::Shown;
                cx.notify();
            }
            TextFieldEvent::Select(_) | TextFieldEvent::Focus => {}
        }
    }

    /// Writes the value into the parts that show it: the sliders, and the hex field unless the user is typing in it.
    fn sync_parts(&mut self, editing: Editing, window: &mut Window, cx: &mut Context<Self>) {
        let color = self.color;
        for (slider, value) in [
            (&self.hue, color.hue),
            (&self.alpha, (color.alpha * 100.).round()),
        ] {
            if slider.read(cx).value().end() != value {
                slider.update(cx, |slider, cx| slider.set_value(value, cx));
            }
        }
        let hex = color.hex();
        let shown = self.hex_text == HexText::Shown;
        self.hex.update(cx, |field, cx| {
            if shown && field.text() != hex {
                field.set_text(&hex, window, cx);
            }
            if field.editing_mode() != editing {
                field.set_editing(editing, window, cx);
            }
        });
    }

    /// Steps `channel` by `delta` on the step grid (React Aria's `incrementX` and kin), as a key or screen reader.
    fn step_area(&mut self, channel: AreaChannel, delta: f32, cx: &mut Context<Self>) {
        let value = snap_to_step(self.color.channel(channel) + delta, 0., AREA_MAX, AREA_STEP);
        self.set_area(channel, value, cx);
    }

    /// Sets `channel` to `value` as a key or screen reader does: a change and a release, only if it moved.
    fn set_area(&mut self, channel: AreaChannel, value: f32, cx: &mut Context<Self>) {
        self.focused = channel;
        if value == self.color.channel(channel) {
            return;
        }
        self.change(self.color.with(channel, value), Spoken::Stepped, cx);
        self.release(cx);
    }

    /// A screen reader's SetValue on `channel`: the step nearest its number.
    fn set_area_value(
        &mut self,
        channel: AreaChannel,
        data: Option<&ActionData>,
        cx: &mut Context<Self>,
    ) {
        let Some(ActionData::NumericValue(target)) = data else {
            return;
        };
        if target.is_finite() {
            let value = snap_to_step(*target as f32, 0., AREA_MAX, AREA_STEP);
            self.set_area(channel, value, cx);
        }
    }

    /// React Aria's `setColorFromPoint`: the saturation and brightness under `position` (saturation grows toward the
    /// start edge's opposite: the left in right to left), on the step grid.
    fn area_point(&mut self, position: Point<Pixels>, rtl: bool, cx: &mut Context<Self>) {
        let size = self.bounds.size;
        if size.width <= px(0.) || size.height <= px(0.) {
            return;
        }
        let x = ((position.x - self.bounds.left()) / size.width).clamp(0., 1.);
        let x = if rtl { 1. - x } else { x };
        let y = ((position.y - self.bounds.top()) / size.height).clamp(0., 1.);
        let snap = |fraction: f32| snap_to_step(fraction * AREA_MAX, 0., AREA_MAX, AREA_STEP);
        let color = self
            .color
            .with(AreaChannel::Saturation, snap(x))
            .with(AreaChannel::Brightness, snap(1. - y));
        if color != self.color {
            self.change(color, Spoken::All, cx);
        }
    }

    /// The pointer being dispatched lets go of the area's thumb: a release, if it held it.
    fn let_go(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.hold.own_grip(window).is_some() {
            self.hold = Hold::Idle;
            self.release(cx);
            cx.notify();
        }
    }

    /// A touch drag on the area (`hit`: its touch layer is under the drag's start). React Aria's area takes a touch
    /// at once (`touch-action: none`): the finger down takes the colour under it, a drag moves it, and the page never
    /// scrolls from the area (a slider instead competes, so a tap stays a tap). Returns whether it took the touch.
    fn touch_drag(
        &mut self,
        event: &TouchDragEvent,
        hit: bool,
        rtl: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.hold.touch_step(event, hit, window) {
            TouchStep::Offer => {
                // Claiming the offer wins the touch now (GPUI's `resolve_touch_drag`).
                window.prevent_default();
                cx.stop_propagation();
                self.hold = Hold::Held {
                    by: Holder::current(window),
                    grip: (),
                };
                self.area_point(event.position, rtl, cx);
                return true;
            }
            TouchStep::Move => {
                cx.stop_propagation();
                self.area_point(event.position, rtl, cx);
            }
            TouchStep::End => {
                cx.stop_propagation();
                self.let_go(window, cx);
            }
            // The area claims at the offer, so it never competes and never wins later.
            TouchStep::Win | TouchStep::Ignore => {}
        }
        false
    }

    /// Chooses a swatch: a change and a release.
    fn choose(&mut self, color: Hsla, cx: &mut Context<Self>) {
        self.change(Hsb::of_hsla(color, self.color), Spoken::All, cx);
        self.release(cx);
    }
}

/// The value a pointer drag on the area carries: the picker it started on.
#[derive(Clone)]
struct AreaDrag(EntityId);

impl Render for AreaDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// Per-picker state kept across frames: the area channels' focus handles and the thumb's animated place, in
/// [`AreaChannel::index`] order.
struct AreaView {
    focus: [FocusHandle; 2],
    thumb: [ThumbMotion; 2],
}

/// The theme's colour picker sizes (docs/widgets-color-picker.md). Plain data like the other groups in
/// theme_tokens.rs.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ColorPickerTokens {
    /// The saturation × brightness area's height (it fills the picker's width).
    pub area_height: Pixels,
    /// The area thumb's diameter.
    pub thumb: Pixels,
    /// A swatch's painted size (its hit area is at least the touch-target minimum), and the preview's.
    pub swatch: Pixels,
}

impl ColorPickerTokens {
    /// The neutral preset's sizes.
    pub const NEUTRAL: ColorPickerTokens = ColorPickerTokens {
        area_height: px(160.),
        thumb: px(20.),
        swatch: px(24.),
    };
}

/// A colour picker's visible pieces, for [`ColorPicker::part`]. The states it sets: `Pressed` (the area held by a
/// pointer or finger: the area and its thumb), `FocusVisible` (the area thumb while a channel has keyboard focus; a
/// swatch focused from the keyboard), `Hovered` (a swatch under the pointer), `Selected` (the swatch of the value),
/// `Disabled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColorPickerPart {
    /// The saturation × brightness area.
    Area,
    /// The area's thumb.
    AreaThumb,
    /// The hue and alpha sliders' tracks (their [`SliderPart::Track`]).
    SliderTrack,
    /// The hue and alpha sliders' thumbs (their [`SliderPart::Thumb`]).
    SliderThumb,
    /// The square showing the value beside the hex field.
    Preview,
    /// Each swatch.
    Swatch,
}

/// The transitions a colour picker runs, from the theme's `motion.toggle`; reduced motion still lands them at once.
#[derive(Clone)]
#[non_exhaustive]
pub struct ColorPickerMotion {
    /// The area thumb's and the sliders' thumbs' slide to a new value after a key, click or screen reader step (a
    /// held thumb follows the pointer at once).
    pub thumb: Transition,
}

impl ColorPickerMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            thumb: motion.toggle.clone(),
        }
    }

    /// The thumbs' slide.
    pub fn thumb(mut self, transition: impl Into<Transition>) -> Self {
        self.thumb = transition.into();
        self
    }
}

/// A colour picker, inline: a saturation × brightness area, a hue slider, an alpha slider (with `alpha(true)`), a
/// preview beside a hex field, and the app's swatches. Put it in a [`Popover`](crate::Popover) or a
/// [`Dialog`](crate::Dialog) for a picker that opens from a button. GPUI's [`Styled`] API styles its outer box.
///
/// Keys (React Aria's area): arrows a step (Shift: ten), Page Up and Page Down ten on brightness, Home and End ten on
/// saturation (mirrored in right to left); the sliders have the slider's keys; Tab moves area, hue, alpha, field and
/// swatches; arrows move between swatches, Enter or Space chooses one. Pointer and touch: a press on the area takes
/// the colour there, a drag moves it. Screen readers: a group with a slider node per area channel (value text naming
/// the channels), the sliders, the field, and a list box of swatches.
#[derive(IntoElement)]
pub struct ColorPicker {
    state: Entity<ColorPickerState>,
    alpha: bool,
    swatches: Vec<(Hsla, Option<SharedString>)>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    parts: StyleSheet<ColorPickerPart>,
    motion: Option<Customize<ColorPickerMotion>>,
    base: Stateful<Div>,
}

impl ColorPicker {
    /// A picker showing `state`, without alpha or swatches.
    pub fn new(state: &Entity<ColorPickerState>) -> Self {
        Self {
            base: div().id(("color-picker", state.entity_id())),
            state: state.clone(),
            alpha: false,
            swatches: Vec::new(),
            disabled: false,
            accessibility_label: None,
            focus_handle: None,
            parts: StyleSheet::default(),
            motion: None,
        }
    }

    /// Shows the alpha slider. The hex field takes alpha either way and shows it while the value is translucent.
    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
        self
    }

    /// Uses a caller-owned focus handle for the area's saturation node (the picker's first Tab stop), so the app can
    /// focus the picker.
    pub fn track_focus(mut self, focus_handle: &FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }

    /// Adds swatches, each named for screen readers by its hex.
    pub fn swatches(mut self, colors: impl IntoIterator<Item = Hsla>) -> Self {
        self.swatches
            .extend(colors.into_iter().map(|color| (color, None)));
        self
    }

    /// Adds a swatch with a name screen readers read ("Ocean").
    pub fn swatch(mut self, color: impl Into<Hsla>, name: impl Into<SharedString>) -> Self {
        self.swatches.push((color.into(), Some(name.into())));
        self
    }

    /// Sets whether the picker ignores input. Every part is skipped by Tab and reads as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the name screen readers read for the picker (default "Color picker"); the area is "`<name>`, Color
    /// picker" (React Aria's `colorInputLabel`).
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

crate::state_style::stylable!(
    ColorPicker,
    ColorPickerPart,
    parts,
    "Styles `part` while it is in `state` (hovered, pressed, focus-visible, selected, disabled), over its base style.",
    ColorPickerMotion,
    motion,
    "Changes the transitions it runs, over the theme's ([`ColorPickerMotion`]).",
);

impl crate::Disableable for ColorPicker {
    fn disabled(self, disabled: bool) -> Self {
        ColorPicker::disabled(self, disabled)
    }
}

impl Styled for ColorPicker {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl InteractiveElement for ColorPicker {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for ColorPicker {}

/// What an area channel's slider node needs.
struct ChannelNode<'a> {
    channel: AreaChannel,
    state: &'a Entity<ColorPickerState>,
    focus: &'a FocusHandle,
    id: &'a str,
    disabled: bool,
}

impl ChannelNode<'_> {
    /// An invisible box over the area that is `channel`'s slider node: value, bounds, value text, focus, Increment,
    /// Decrement and SetValue (React Aria's hidden range input per channel).
    fn element(self, window: &Window, cx: &App) -> impl IntoElement + use<> {
        let Self {
            channel,
            state,
            focus,
            id,
            disabled,
        } = self;
        let s = state.read(cx);
        let node_id: SharedString = format!("{id}-{}", channel.name().to_lowercase()).into();
        let actions = [
            (AccessibleAction::Increment, AREA_STEP),
            (AccessibleAction::Decrement, -AREA_STEP),
        ];
        div()
            .id(node_id.clone())
            .accessibility_id(node_id)
            .absolute()
            .size_full()
            .role(Role::Slider)
            .aria_label(channel.name())
            .aria_numeric_value(f64::from(s.color.channel(channel)))
            .aria_value(area_value_text(s.color, channel, s.spoken))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(f64::from(AREA_MAX))
            .aria_numeric_value_step(f64::from(AREA_STEP))
            .aria_orientation(channel.orientation())
            // Keep the current focus in the dispatch tree while disabled, so Tab can still leave.
            .when(!disabled || focus.is_focused(window), |this| {
                this.track_focus(
                    &focus
                        .clone()
                        .tab_index(0)
                        .tab_stop(!disabled && s.focused == channel),
                )
            })
            .when(!disabled, |this| {
                let this = actions.into_iter().fold(this, |this, (action, delta)| {
                    let state = state.clone();
                    this.on_a11y_action(action, move |_, _, cx| {
                        state.update(cx, |state, cx| state.step_area(channel, delta, cx));
                    })
                });
                let state = state.clone();
                this.on_a11y_action(AccessibleAction::SetValue, move |data, _, cx| {
                    state.update(cx, |state, cx| state.set_area_value(channel, data, cx));
                })
            })
            .a11y_disabled(disabled)
    }
}

impl RenderOnce for ColorPicker {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.color_picker.then(&self.parts);
        let disabled = self.disabled;
        let editing = if disabled {
            Editing::Disabled
        } else {
            Editing::Editable
        };
        self.state
            .update(cx, |state, cx| state.sync_parts(editing, window, cx));
        let theme = cx.theme();
        let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
        let ring_look = ring_style(theme, false);
        let tokens = theme.color_picker;
        let track = theme.size.toggle(crate::ControlSize::Medium).slider_track;
        let reduce_motion = theme.motion.reduce_motion;
        let shadow = theme.shadow.sm.clone();
        let motion = ColorPickerMotion::from_theme(&theme.motion);
        let transition = match self.motion.take() {
            Some(customize) => customize(motion),
            None => motion,
        }
        .thumb;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let entity_id = self.state.entity_id();
        let (id, color, held) = {
            let s = self.state.read(cx);
            let held = s.hold.grip().is_some();
            (s.id.clone(), s.color, held)
        };
        let value = color.hsla();
        let opaque = Hsla { a: 1., ..value };
        let label = self
            .accessibility_label
            .clone()
            .unwrap_or_else(|| "Color picker".into());

        // The area: React Aria's `getThumbPosition`, saturation from the start edge, brightness from the bottom.
        let at = [
            color.saturation / AREA_MAX,
            1. - color.brightness / AREA_MAX,
        ];
        let view = window.use_keyed_state(("color-area", entity_id), cx, |_, cx| AreaView {
            focus: [cx.focus_handle(), cx.focus_handle()],
            thumb: at.map(|at| ThumbMotion::new(at, reduce_motion)),
        });
        // A held thumb follows the finger; a key, click or screen reader step slides it.
        let slide = (!held).then_some(transition.clone());
        let (mut focus, at) = view.update(cx, |view, cx| {
            let [x, y] = &mut view.thumb;
            let at = [
                x.sample(at[0], slide.clone(), window, cx),
                y.sample(at[1], slide, window, cx),
            ];
            (view.focus.clone(), at)
        });
        if let Some(handle) = self.focus_handle.clone() {
            focus[AreaChannel::Saturation.index()] = handle;
        }
        let area_focused = focus.iter().any(|handle| handle.is_focused(window));
        let ringed = area_focused && window.last_input_was_keyboard();
        let parts = &self.parts;
        let active = |on: &[(bool, State)]| -> Vec<State> {
            on.iter()
                .chain(&[(disabled, State::Disabled)])
                .filter_map(|(on, state)| on.then_some(*state))
                .collect()
        };
        let (outset, ring) = ring_band(cx.theme().parts.ring, size.focus_ring_width);
        let thumb = div()
            .id("color-area-thumb")
            .debug_selector(|| "color-area-thumb".into())
            .absolute()
            .when(rtl, |this| {
                this.right(relative(at[0])).mr(-(tokens.thumb / 2.))
            })
            .when(!rtl, |this| {
                this.left(relative(at[0])).ml(-(tokens.thumb / 2.))
            })
            .top(relative(at[1]))
            .mt(-(tokens.thumb / 2.))
            .size(tokens.thumb)
            .rounded(radius.full)
            .border(size.border_width * 2.)
            .border_color(colors.background)
            .shadow(shadow)
            .bg(opaque)
            .when(ringed, |this| {
                this.child(
                    div()
                        .absolute()
                        .top(-outset)
                        .left(-outset)
                        .right(-outset)
                        .bottom(-outset)
                        .rounded(radius.full)
                        .border(ring)
                        .border_color(colors.ring),
                )
            });
        let thumb = apply_part(
            parts,
            ColorPickerPart::AreaThumb,
            thumb,
            &active(&[(held, State::Pressed), (ringed, State::FocusVisible)]),
            &[],
            None,
        );
        let node = |channel: AreaChannel| {
            ChannelNode {
                channel,
                state: &self.state,
                focus: &focus[channel.index()],
                id: &id,
                disabled,
            }
            .element(window, cx)
        };
        let nodes = [node(AreaChannel::Saturation), node(AreaChannel::Brightness)];
        let bounds_state = self.state.clone();
        let area = div()
            .id(SharedString::from(format!("{id}-area")))
            .accessibility_id(SharedString::from(format!("{id}-area")))
            .debug_selector(|| "color-area".into())
            .role(Role::Group)
            .aria_label(SharedString::from(format!("{label}, Color picker")))
            .relative()
            .w_full()
            .h(tokens.area_height)
            .rounded(radius.md)
            .bg(Hsb::pure_hue(color.hue))
            // Saturation: white at the start edge to clear; brightness: clear at the top to black.
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(radius.md)
                    .bg(linear_gradient(
                        if rtl { 270. } else { 90. },
                        linear_color_stop(gpui::white(), 0.),
                        linear_color_stop(
                            Hsla {
                                a: 0.,
                                ..gpui::white()
                            },
                            1.,
                        ),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(radius.md)
                    .bg(linear_gradient(
                        0.,
                        linear_color_stop(gpui::black(), 0.),
                        linear_color_stop(transparent_black(), 1.),
                    )),
            )
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if bounds_state.read(cx).bounds != bounds {
                            bounds_state.update(cx, |state, _| state.bounds = bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(nodes)
            .child(thumb)
            .when(!disabled, |this| {
                let state = self.state.clone();
                let keys = self.state.clone();
                let focus_keys = focus.clone();
                let focus_press = focus.clone();
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    if let Some((channel, delta)) = area_key(&event.keystroke, rtl) {
                        keys.update(cx, |state, cx| state.step_area(channel, delta, cx));
                        window.focus(&focus_keys[channel.index()], cx);
                        cx.stop_propagation();
                    }
                })
                .on_mouse_down(MouseButton::Left, {
                    let state = state.clone();
                    move |event, window, cx| {
                        let rtl = LayoutDirection::global(cx).is_rtl();
                        let channel = state.update(cx, |state, cx| {
                            if !state.hold.open(window) {
                                return state.focused;
                            }
                            state.hold = Hold::Held {
                                by: Holder::current(window),
                                grip: (),
                            };
                            state.area_point(event.position, rtl, cx);
                            state.focused
                        });
                        window.focus(&focus_press[channel.index()], cx);
                    }
                })
                .on_drag(AreaDrag(entity_id), |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_drag_move({
                    let state = state.clone();
                    move |event: &gpui::DragMoveEvent<AreaDrag>, window, cx| {
                        if event.drag(cx).0 != entity_id {
                            return;
                        }
                        let rtl = LayoutDirection::global(cx).is_rtl();
                        let position = event.event.position;
                        state.update(cx, |state, cx| {
                            if state.hold.own_grip(window).is_some() {
                                state.area_point(position, rtl, cx);
                            }
                        });
                    }
                })
                .on_mouse_up(MouseButton::Left, {
                    let state = state.clone();
                    move |_, window, cx| state.update(cx, |state, cx| state.let_go(window, cx))
                })
                .on_mouse_up_out(MouseButton::Left, {
                    let state = state.clone();
                    move |_, window, cx| state.update(cx, |state, cx| state.let_go(window, cx))
                })
                .child(touch_drag_layer(move |event, hit, window, cx| {
                    let rtl = LayoutDirection::global(cx).is_rtl();
                    let took = state.update(cx, |state, cx| {
                        state.touch_drag(event, hit, rtl, window, cx)
                    });
                    if took {
                        let channel = state.read(cx).focused;
                        window.focus(&focus[channel.index()], cx);
                    }
                }))
            });
        let area = apply_part(
            parts,
            ColorPickerPart::Area,
            area,
            &active(&[(held, State::Pressed)]),
            &[],
            None,
        )
        .a11y_disabled(disabled);

        // The sliders: their fill hidden, the channel's gradient on (or behind) the track, the thumb in the colour.
        let slider_parts = |slider: Slider, thumb: Hsla| {
            slider
                .disabled(disabled)
                .motion({
                    let transition = transition.clone();
                    move |m| m.thumb(transition.clone())
                })
                .part(SliderPart::Range, |s| s.bg(transparent_black()))
                .part(SliderPart::Thumb, |s| s.bg(thumb))
                .parts(parts.forward(ColorPickerPart::SliderTrack, SliderPart::Track))
                .parts(parts.forward(ColorPickerPart::SliderThumb, SliderPart::Thumb))
        };
        let (hue_state, alpha_state) = {
            let s = self.state.read(cx);
            (s.hue.clone(), s.alpha.clone())
        };
        // React Aria's hue track: red, yellow, green, cyan, blue, magenta, red; GPUI's gradients take two stops, so
        // one segment per pair, laid out from the start edge.
        let hues = [0., 60., 120., 180., 240., 300., 360.];
        let segments = hues.windows(2).map(|pair| {
            div().flex_1().h_full().bg(linear_gradient(
                if rtl { 270. } else { 90. },
                linear_color_stop(Hsb::pure_hue(pair[0]), 0.),
                linear_color_stop(Hsb::pure_hue(pair[1]), 1.),
            ))
        });
        let hue_slider = div()
            .relative()
            .w_full()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(relative(0.5))
                    .mt(-(track / 2.))
                    .h(track)
                    .rounded(radius.full)
                    .overflow_hidden()
                    .flex()
                    .when(rtl, |this| this.flex_row_reverse())
                    .children(segments),
            )
            .child(slider_parts(
                Slider::new(&hue_state)
                    .accessibility_id(SharedString::from(format!("{id}-hue")))
                    .accessibility_label(text(Text::Hue))
                    .value_text(|hue| format!("{hue}°").into())
                    .part(SliderPart::Track, |s| s.bg(transparent_black())),
                Hsb::pure_hue(color.hue),
            ));
        let alpha_slider = self.alpha.then(|| {
            slider_parts(
                Slider::new(&alpha_state)
                    .accessibility_id(SharedString::from(format!("{id}-alpha")))
                    .accessibility_label(text(Text::Alpha))
                    .value_text(|alpha| format!("{alpha}%").into())
                    .part(SliderPart::Track, |s| {
                        s.bg(linear_gradient(
                            if rtl { 270. } else { 90. },
                            linear_color_stop(Hsla { a: 0., ..opaque }, 0.),
                            linear_color_stop(opaque, 1.),
                        ))
                    }),
                value,
            )
        });

        let preview = div()
            .id("color-preview")
            .debug_selector(|| "color-preview".into())
            .flex_none()
            .size(tokens.swatch)
            .rounded(radius.md)
            .border(size.border_width)
            .border_color(colors.border)
            .bg(value);
        let preview = apply_part(
            parts,
            ColorPickerPart::Preview,
            preview,
            &active(&[]),
            &[],
            None,
        );
        let hex_row = div()
            .flex()
            .items_center()
            .gap(size.control(crate::ControlSize::Medium).gap)
            .child(preview)
            .child(div().flex_1().child(self.state.read(cx).hex.clone()));

        // The swatches: one list box (React Aria's `ColorSwatchPicker`), one Tab stop, arrows between them.
        let count = self.swatches.len();
        let handles = roving::focus_handles(("color-swatches", entity_id), count, window, cx);
        let shown_hex = color.hex();
        let selected: Vec<bool> = self
            .swatches
            .iter()
            .map(|(swatch, _)| Hsb::of_hsla(*swatch, color).hex() == shown_hex)
            .collect();
        let slots: Vec<Slot> = handles
            .iter()
            .zip(&selected)
            .map(|(handle, selected)| Slot {
                disabled,
                selected: *selected,
                focused: handle.is_focused(window),
            })
            .collect();
        let stop = roving::tab_stop(&slots);
        let swatch_pointer: Vec<PointerStyle> = match disabled {
            true => Vec::new(),
            false => ring_and_press(ring_look.clone(), None)
                .into_iter()
                .chain([bare(State::Hovered, Pointer::Hover)])
                .collect(),
        };
        let swatches = self
            .swatches
            .iter()
            .enumerate()
            .map(|(ix, (swatch, name))| {
                let swatch = *swatch;
                let node_id: SharedString = format!("{id}-swatch-{ix}").into();
                let name = name
                    .clone()
                    .unwrap_or_else(|| Hsb::of_hsla(swatch, color).hex().into());
                let state = self.state.clone();
                let element = div()
                    .id(node_id.clone())
                    .accessibility_id(node_id)
                    .debug_selector(move || format!("color-swatch-{ix}"))
                    .role(Role::ListBoxOption)
                    .aria_label(name)
                    .aria_selected(selected[ix])
                    .aria_position_in_set(ix + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(size.min_touch_target)
                    .rounded(radius.full)
                    .border(ring)
                    .border_color(transparent_black())
                    .when(!disabled || handles[ix].is_focused(window), |this| {
                        this.track_focus(
                            &handles[ix]
                                .clone()
                                .tab_index(0)
                                .tab_stop(!disabled && stop == Some(ix)),
                        )
                    })
                    .when(!disabled, |this| {
                        this.cursor_pointer().on_click(move |_, _, cx| {
                            state.update(cx, |state, cx| state.choose(swatch, cx));
                        })
                    })
                    .child(
                        div()
                            .size(tokens.swatch)
                            .rounded(radius.full)
                            .border(size.border_width)
                            .border_color(colors.border)
                            .bg(swatch)
                            .when(selected[ix], |this| {
                                this.border(size.border_width * 2.)
                                    .border_color(colors.foreground)
                            }),
                    );
                apply_part(
                    parts,
                    ColorPickerPart::Swatch,
                    element,
                    &active(&[(selected[ix], State::Selected)]),
                    &swatch_pointer,
                    None,
                )
                .a11y_disabled(disabled)
            });
        let swatches: Vec<_> = swatches.collect();
        let swatch_list = (count > 0).then(|| {
            let disabled_slots: Vec<bool> = slots.iter().map(|slot| slot.disabled).collect();
            let handles = handles.clone();
            div()
                .id(SharedString::from(format!("{id}-swatches")))
                .accessibility_id(SharedString::from(format!("{id}-swatches")))
                .role(Role::ListBox)
                .aria_label(text(Text::Swatches))
                .aria_orientation(Orientation::Horizontal)
                .flex()
                .flex_wrap()
                .when(rtl, |this| this.flex_row_reverse())
                .on_key_down(move |event, window, cx| {
                    roving::move_focus(event, Arrows::Both, &handles, &disabled_slots, window, cx);
                })
                .children(swatches)
                .a11y_disabled(disabled)
        });

        let gap = size.control(crate::ControlSize::Medium).gap;
        self.base
            .accessibility_id(id.clone())
            .role(Role::Group)
            .aria_label(label)
            .flex()
            .flex_col()
            .gap(gap)
            .child(area)
            .child(hue_slider)
            .children(alpha_slider)
            .child(hex_row)
            .children(swatch_list)
            .a11y_disabled(disabled)
    }
}

pub mod elastic; // the generic colour picker: thumbs as stretching knobs
#[cfg(test)]
mod tests;
