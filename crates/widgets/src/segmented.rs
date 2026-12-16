//! A segmented control: one choice of a few, a thumb sliding to the chosen segment (UIKit's `UISegmentedControl`,
//! Flutter's `CupertinoSlidingSegmentedControl` and `SegmentedButton`, Radix's single `ToggleGroup`). Radio group
//! semantics and keyboard (WAI-ARIA APG Radio Group, through roving.rs); a press or finger drag across the segments
//! moves the thumb and selects where it lifts, as iOS does. Written for Parallax on gpui-kit's radio group pattern
//! (radio.rs) and the shared indicator (indicator.rs); see docs/widgets-navigation.md.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, Div, HitboxBehavior, InteractiveElement, Interactivity, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels,
    RenderOnce, Role, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Toggled, TouchDragEvent, TouchDragKind, TouchDragStart, TouchPhase,
    Window, accesskit, canvas, div, point, prelude::FluentBuilder as _, px,
};
use parallax_motion::Transition;

use crate::{
    ActiveTheme as _, ControlSize, Customize, Material, MotionTokens, State, StyleSheet,
    StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    glow,
    indicator::Indicator,
    ink::pressable,
    part_draw::{ring_overlay, ring_style},
    part_style::{apply_part, ring_and_press},
    pointer::{Holder, press_by_touch},
    press_morph,
    roving::{self, Arrows, Slot},
    theme_text::Typeset as _,
    theme_tokens::MaterialExt as _,
};

type ChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A segmented control's pieces, for [`SegmentedControl::part`] and [`SegmentedControl::part_state`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SegmentedPart {
    /// The visible track holding the segments (the outer box is the touch-target hit area).
    Track,
    /// Each segment: padding, text.
    Segment,
    /// The thumb under the selected segment.
    Thumb,
    /// A segment's label text.
    Label,
    /// A segment's icon box (given with [`SegmentItem::icon`]), `theme.size.control(Medium).icon_size` square.
    Icon,
}

/// The transitions a segmented control runs; defaults from `theme.motion`. Change them with
/// [`SegmentedControl::motion`].
#[derive(Clone)]
#[non_exhaustive]
pub struct SegmentedMotion {
    /// The thumb sliding to a segment (`theme.motion.indicator`).
    pub thumb: Transition,
    /// G4: a pressed segment's corner radius morphing, with `parts.press_morph` (`theme.motion.toggle`).
    pub press: Transition,
}

impl SegmentedMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            thumb: motion.indicator.clone(),
            press: motion.toggle.clone(),
        }
    }

    /// A pressed segment's radius morph.
    pub fn press(mut self, transition: impl Into<Transition>) -> Self {
        self.press = transition.into();
        self
    }

    /// The thumb's slide.
    pub fn thumb(mut self, transition: impl Into<Transition>) -> Self {
        self.thumb = transition.into();
        self
    }
}

/// One item of a [`SegmentedControl`] or a [`ButtonGroup`](crate::ButtonGroup): its label (the accessible name, and
/// its text unless [`SegmentItem::content`] replaces it), an optional icon, whether it is disabled.
pub struct SegmentItem {
    pub(crate) label: SharedString,
    pub(crate) icon: Option<AnyElement>,
    pub(crate) content: Option<AnyElement>,
    pub(crate) disabled: bool,
}

impl SegmentItem {
    /// An enabled item.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            content: None,
            disabled: false,
        }
    }

    /// Shows `icon` before the label, in the [`SegmentedPart::Icon`] box (a button group's [`ButtonPart::Icon`](crate::ButtonPart::Icon)).
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// The item's own content (an icon) in place of its label text: the label stays its name.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Sets whether the item ignores input and is skipped by the arrow keys.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A press or finger moving across the segments. The thumb follows the segment under it; lifting on another
/// segment than the one pressed selects it (lifting on the same one is a click, which the segment handles).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Idle,
    /// A finger is down; GPUI offered its drag (it becomes `Dragging` once it moves past the slop).
    TouchOffered,
    /// A mouse press or a finger past the slop, started on segment `from`, now over `over`.
    Dragging {
        from: usize,
        over: usize,
    },
}

/// What a drag input does: the next drag state and the segment to select, if any.
fn drag_step(drag: Drag, input: DragInput, enabled: &[bool]) -> (Drag, Option<usize>) {
    let usable = |ix: usize| enabled.get(ix).copied().unwrap_or(false);
    match (drag, input) {
        (_, DragInput::Press { over: Some(over) }) if usable(over) => {
            (Drag::Dragging { from: over, over }, None)
        }
        (_, DragInput::Press { .. }) => (Drag::Idle, None),
        (_, DragInput::TouchDown) => (Drag::TouchOffered, None),
        (
            Drag::TouchOffered,
            DragInput::TouchPastSlop {
                from: Some(from),
                over,
            },
        ) if usable(from) => {
            let over = over.filter(|&ix| usable(ix)).unwrap_or(from);
            (Drag::Dragging { from, over }, None)
        }
        (Drag::Dragging { from, over }, DragInput::Move { over: to }) => {
            let over = to.filter(|&ix| usable(ix)).unwrap_or(over);
            (Drag::Dragging { from, over }, None)
        }
        (Drag::Dragging { from, over, .. }, DragInput::Release) => {
            (Drag::Idle, (over != from).then_some(over))
        }
        (_, DragInput::Release | DragInput::Cancel) => (Drag::Idle, None),
        (drag, DragInput::Move { .. } | DragInput::TouchPastSlop { .. }) => (drag, None),
    }
}

/// A pointer event as the drag sees it: the segment under the pointer, from the track's last layout.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DragInput {
    /// A mouse press on the track.
    Press {
        over: Option<usize>,
    },
    /// A finger down on the track.
    TouchDown,
    /// That finger won its drag: the segment it started on and the one it is over.
    TouchPastSlop {
        from: Option<usize>,
        over: Option<usize>,
    },
    Move {
        over: Option<usize>,
    },
    Release,
    Cancel,
}

/// The segment whose column holds `x`, from the segments' bounds; past either end, the nearest one.
fn segment_at(x: Pixels, segments: &[Bounds<Pixels>]) -> Option<usize> {
    let distance = |bounds: &Bounds<Pixels>| {
        (bounds.left() - x)
            .max(x - bounds.right())
            .max(Pixels::ZERO)
            .as_f32()
    };
    (0..segments.len()).min_by(|&a, &b| distance(&segments[a]).total_cmp(&distance(&segments[b])))
}

/// Per-control state kept across frames: the track's layout, the thumb, the drag.
struct SegmentedState {
    track: ScrollHandle,
    thumb: Indicator,
    drag: Drag,
    /// Whose the drag is.
    by: Holder,
}

impl SegmentedState {
    /// Whether the pointer being dispatched may start a drag: no other one has it.
    fn open(&self, window: &Window) -> bool {
        self.drag == Drag::Idle || !self.by.blocks(window)
    }

    /// The segments' bounds in window coordinates (the thumb is the track's first child).
    fn segments(&self, count: usize) -> Vec<Bounds<Pixels>> {
        (1..=count)
            .filter_map(|ix| self.track.bounds_for_item(ix))
            .collect()
    }
}

/// A segmented control: radio group semantics and keyboard (one Tab stop; every arrow moves and selects, right to
/// left mirrored; Home and End), a click or tap selects, and a press or finger drag slides the thumb across the
/// segments, selecting where it lifts. Segments share the track's width equally.
///
/// Selection is the app's: [`SegmentedControl::selected`] and [`SegmentedControl::on_change`]. Each segment's node id
/// is `<id>-segment-<index>`; the group's is the control's id.
#[derive(IntoElement)]
pub struct SegmentedControl {
    id: SharedString,
    base: Stateful<Div>,
    style: StyleRefinement,
    parts: StyleSheet<SegmentedPart>,
    motion: Option<Customize<SegmentedMotion>>,
    segments: Vec<SegmentItem>,
    selected: Option<usize>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl SegmentedControl {
    /// An empty control with nothing selected.
    pub fn new(id: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            base: div().id(id.clone()),
            id,
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            segments: Vec::new(),
            selected: None,
            disabled: false,
            accessibility_label: None,
            on_change: None,
        }
    }

    /// Adds a segment.
    pub fn segment(mut self, segment: SegmentItem) -> Self {
        self.segments.push(segment);
        self
    }

    /// Adds segments.
    pub fn segments(mut self, segments: impl IntoIterator<Item = SegmentItem>) -> Self {
        self.segments.extend(segments);
        self
    }

    /// Which segment is selected.
    pub fn selected(mut self, selected: impl Into<Option<usize>>) -> Self {
        self.selected = selected.into();
        self
    }

    /// Sets whether the whole control ignores input.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The group's name screen readers read.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Handles a request to select a segment (its index).
    pub fn on_change(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

crate::state_style::stylable!(
    SegmentedControl,
    SegmentedPart,
    parts,
    "Refines `part` while in `state`: a segment's `Selected`, `Pressed`, `FocusVisible` or `Disabled`; the track's `Disabled`.",
    SegmentedMotion,
    motion,
    "Changes the transitions, starting from the theme's.",
);

impl Styled for SegmentedControl {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl InteractiveElement for SegmentedControl {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for SegmentedControl {}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, size, nav, radius) = (theme.colors, theme.size, theme.size.nav, theme.radius);
        let metrics = size.control(ControlSize::Medium);
        let (label_role, thumb_material, glass) = (
            theme.text.control(ControlSize::Medium),
            theme.material.control,
            theme.material.glass,
        );
        let parts = &theme.styles.segmented.then(&self.parts);
        let reduce_motion = theme.motion.reduce_motion;
        let motion = SegmentedMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let scale = cx.text_scale_factor();
        let rtl = crate::LayoutDirection::global(cx).is_rtl();
        let morph = cx.theme().parts.press_morph;
        let press_transition = motion.press.clone();

        let count = self.segments.len();
        let disabled: Vec<bool> = self
            .segments
            .iter()
            .map(|segment| self.disabled || segment.disabled)
            .collect();
        let enabled: Rc<[bool]> = disabled.iter().map(|d| !d).collect();
        let handles = roving::focus_handles(
            SharedString::from(format!("{}-segments", self.id)),
            count,
            window,
            cx,
        );
        let slots: Vec<Slot> = (0..count)
            .map(|ix| Slot {
                disabled: disabled[ix],
                selected: self.selected == Some(ix),
                focused: handles[ix].is_focused(window),
            })
            .collect();
        let stop = roving::tab_stop(&slots);

        let state = window.use_keyed_state(
            SharedString::from(format!("{}-state", self.id)),
            cx,
            |_, _| SegmentedState {
                track: ScrollHandle::new(),
                thumb: Indicator::Unplaced,
                drag: Drag::Idle,
                by: Holder::Mouse,
            },
        );
        let (track, thumb, drag) = state.update(cx, |state, cx| {
            let shown = match state.drag {
                Drag::Dragging { over, .. } => Some(over),
                Drag::Idle | Drag::TouchOffered => self.selected,
            };
            // The thumb is the track's first child, so segment `ix` is child `ix + 1`.
            // A selection past the last segment (the list shrank under it) shows no thumb.
            let thumb = state.thumb.follow(
                &state.track,
                shown
                    .filter(|ix| *ix < self.segments.len())
                    .map(|ix| ix + 1),
                motion.thumb,
                reduce_motion,
                glass.stretch,
                window,
                cx,
            );
            (state.track.clone(), thumb, state.drag)
        });
        let pressed_segment = match drag {
            Drag::Dragging { over, .. } => Some(over),
            Drag::Idle | Drag::TouchOffered => None,
        };

        let on_change = self.on_change;
        let segments: Vec<AnyElement> = self
            .segments
            .into_iter()
            .enumerate()
            .map(|(ix, segment)| {
                let selected = self.selected == Some(ix);
                let id: SharedString = format!("{}-segment-{ix}", self.id).into();
                let states: Vec<State> = [
                    (pressed_segment == Some(ix)).then_some(State::Pressed),
                    selected.then_some(State::Selected),
                    disabled[ix].then_some(State::Disabled),
                ]
                .into_iter()
                .flatten()
                .collect();
                let overlay = ring_overlay(
                    gpui::ElementId::Name(format!("{}-ring-{ix}", self.id).into()),
                    &handles[ix],
                    radius.md,
                    true,
                    window,
                    cx,
                );
                let pointer = ring_and_press(ring_style(cx.theme(), overlay.is_some()), None);
                let handle = handles[ix].clone();
                let tracked = !disabled[ix] || handle.is_focused(window);
                let text = match (disabled[ix], selected) {
                    (true, _) => colors.muted_foreground.opacity(0.5),
                    (false, true) => colors.foreground,
                    (false, false) => colors.muted_foreground,
                };
                div()
                    .id(id.clone())
                    .accessibility_id(id.clone())
                    .role(Role::RadioButton)
                    .aria_label(segment.label.clone())
                    .aria_toggled(match selected {
                        true => Toggled::True,
                        false => Toggled::False,
                    })
                    .aria_selected(selected)
                    .aria_position_in_set(ix + 1)
                    .aria_size_of_set(count)
                    .flex()
                    .flex_1()
                    .flex_basis(Pixels::ZERO)
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .px(metrics.padding_x / 2.)
                    .rounded(press_morph::radius(
                        gpui::ElementId::Name(format!("{id}-morph").into()),
                        pressed_segment == Some(ix),
                        radius.md,
                        morph,
                        press_transition.clone(),
                        window,
                        cx,
                    ))
                    .border(size.focus_ring_width)
                    .border_color(gpui::transparent_black())
                    .gap(metrics.gap)
                    .typeset(label_role, scale)
                    .text_color(text)
                    .when(tracked, |this| {
                        this.track_focus(&handle.tab_index(0).tab_stop(stop == Some(ix)))
                    })
                    // The selected segment takes no activation, as a checked radio.
                    .when(!disabled[ix] && !selected, |this| {
                        this.when_some(on_change.clone(), |this, on_change| {
                            this.on_click(move |_, window, cx| on_change(ix, window, cx))
                        })
                    })
                    .children(segment.icon.map(|icon| {
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(metrics.icon_size)
                            .child(icon)
                            .refine_style(&parts.resolve(SegmentedPart::Icon, &states))
                    }))
                    .map(|this| match segment.content {
                        Some(content) => this.child(content),
                        None => this.child(
                            div()
                                .child(segment.label)
                                .refine_style(&parts.resolve(SegmentedPart::Label, &states)),
                        ),
                    })
                    .when(overlay.is_some(), |this| this.relative())
                    .children(overlay)
                    .map(|this| {
                        apply_part(parts, SegmentedPart::Segment, this, &states, &pointer, None)
                    })
                    .map(|this| {
                        pressable(
                            this,
                            gpui::ElementId::Name(format!("{id}-ink").into()),
                            None,
                            handles[ix].is_focused(window),
                            window,
                            cx,
                        )
                    })
                    .a11y_disabled(disabled[ix])
                    .into_any_element()
            })
            .collect();

        // G13: the thumb, when it is glass, lights where a press lands on the control.
        let light = glow::track(SharedString::from(format!("{}-glow", self.id)), window, cx);
        let thumb_material = match (thumb_material, thumb) {
            (Material::Backdrop(thumb_glass), Some(bounds)) if glass.glow => {
                let now = cx.background_executor().now();
                light.update(cx, |light, _| {
                    let origin = track.bounds().origin;
                    light.place(Bounds::new(
                        point(origin.x + bounds.origin.x, origin.y + bounds.origin.y),
                        bounds.size,
                    ));
                    Material::Backdrop(light.light(thumb_glass, now, window))
                })
            }
            (material, _) => material,
        };
        // The thumb is the track's first child even before a selection, so segment indices never shift by one.
        let thumb = thumb
            .map(|bounds| {
                div()
                    .debug_selector(|| "segmented-thumb".into())
                    .absolute()
                    .left(bounds.origin.x)
                    .top(bounds.origin.y)
                    .w(bounds.size.width)
                    .h(bounds.size.height)
                    .rounded(radius.md)
                    .material(thumb_material)
                    .shadow(cx.theme().shadow.sm.clone())
                    .refine_style(&parts.resolve(SegmentedPart::Thumb, &[]))
            })
            .or(Some(div().absolute().w(px(0.)).h(px(0.))));

        // Mouse and finger drags across the track, outside the segments' own clicks.
        let drag_layer = (!self.disabled).then(|| {
            let (state, on_change, enabled) = (state.clone(), on_change.clone(), enabled.clone());
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let feed = {
                        let (state, on_change, enabled) =
                            (state.clone(), on_change.clone(), enabled.clone());
                        move |input: &dyn Fn(&[Bounds<Pixels>]) -> Option<DragInput>,
                              window: &mut Window,
                              cx: &mut App| {
                            let (before, picked) = state.update(cx, |state, _| {
                                let current = Holder::current(window);
                                let segments = state.segments(enabled.len());
                                let Some(input) = input(&segments) else {
                                    return (state.drag, None);
                                };
                                let starts =
                                    matches!(input, DragInput::Press { .. } | DragInput::TouchDown);
                                if !(starts && state.open(window) || state.by == current) {
                                    return (state.drag, None);
                                }
                                state.by = current;
                                let before = state.drag;
                                let (next, picked) = drag_step(state.drag, input, &enabled);
                                state.drag = next;
                                (before, picked)
                            });
                            if state.read(cx).drag != before {
                                window.refresh();
                            }
                            if let (Some(ix), Some(on_change)) = (picked, &on_change) {
                                on_change(ix, window, cx);
                            }
                        }
                    };
                    let feed = Rc::new(feed);
                    let (down, hit) = (feed.clone(), hitbox.clone());
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase.bubble()
                            && event.button == MouseButton::Left
                            && hit.is_hovered(window)
                            && !press_by_touch(window)
                        {
                            let x = event.position.x;
                            down(
                                &|segments| {
                                    Some(DragInput::Press {
                                        over: segment_at(x, segments),
                                    })
                                },
                                window,
                                cx,
                            );
                        }
                    });
                    let moved = feed.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase.bubble() && event.pressed_button == Some(MouseButton::Left) {
                            let x = event.position.x;
                            moved(
                                &|segments| {
                                    Some(DragInput::Move {
                                        over: segment_at(x, segments),
                                    })
                                },
                                window,
                                cx,
                            );
                        }
                    });
                    let up = feed.clone();
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase.bubble()
                            && event.button == MouseButton::Left
                            && !press_by_touch(window)
                        {
                            up(&|_| Some(DragInput::Release), window, cx);
                        }
                    });
                    let (touch, touch_state) = (feed, state.clone());
                    let hit = hitbox;
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if !phase.bubble() {
                            return;
                        }
                        let (start, at) = (event.start_position, event.position);
                        let input = match (event.phase, event.start) {
                            (TouchPhase::Started, TouchDragStart::Down) => {
                                if !hit.is_hovered(window)
                                    || window.default_prevented()
                                    || !touch_state.read(cx).open(window)
                                {
                                    return;
                                }
                                window.compete_for_touch_drag(TouchDragKind::Horizontal);
                                DragInput::TouchDown
                            }
                            (
                                TouchPhase::Started,
                                TouchDragStart::PastSlop(TouchDragKind::Horizontal),
                            ) => DragInput::TouchPastSlop {
                                from: None,
                                over: None,
                            },
                            // A drag of another kind won: what holds the segments follows it.
                            (TouchPhase::Started, TouchDragStart::PastSlop(_)) => return,
                            (TouchPhase::Moved, _) => DragInput::Move { over: None },
                            (TouchPhase::Ended, _) => DragInput::Release,
                            (TouchPhase::Cancelled, _) => DragInput::Cancel,
                        };
                        touch(
                            &|segments| {
                                Some(match input {
                                    DragInput::TouchPastSlop { .. } => DragInput::TouchPastSlop {
                                        from: segment_at(start.x, segments),
                                        over: segment_at(at.x, segments),
                                    },
                                    DragInput::Move { .. } => DragInput::Move {
                                        over: segment_at(at.x, segments),
                                    },
                                    input => input,
                                })
                            },
                            window,
                            cx,
                        );
                    });
                },
            )
            .absolute()
            .size_full()
        });

        let key_handler = {
            let (handles, on_change) = (handles.clone(), on_change.clone());
            let selected = self.selected;
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let Some(target) =
                    roving::move_focus(event, Arrows::Both, &handles, &disabled, window, cx)
                else {
                    return;
                };
                // Selection follows focus in a radio group.
                if let (true, Some(on_change)) = (selected != Some(target), &on_change) {
                    on_change(target, window, cx);
                }
            }
        };

        let track_states: Vec<State> = self
            .disabled
            .then_some(State::Disabled)
            .into_iter()
            .collect();
        let track_view = glow::listen(div().id("track"), &light)
            .relative()
            .flex()
            // Right to left: the first segment sits at the right, as UIKit mirrors it.
            .when(rtl, |this| this.flex_row_reverse())
            .w_full()
            .overflow_x_scroll()
            .track_scroll(&track)
            .h(nav.segmented_height)
            .p(nav.segmented_inset)
            .rounded(radius.md)
            .bg(colors.muted)
            .children(thumb)
            .children(segments)
            .refine_style(&parts.resolve(SegmentedPart::Track, &track_states));

        self.base
            .role(Role::RadioGroup)
            .aria_orientation(accesskit::Orientation::Horizontal)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .relative()
            .flex()
            .items_center()
            .min_h(size.min_touch_target)
            .on_key_down(key_handler)
            .child(track_view)
            .children(drag_layer)
            .refine_style(&self.style)
            .a11y_disabled(self.disabled)
    }
}

pub mod elastic; // the generic one: the owner's baseline, every number a derived field

#[cfg(test)]
mod tests;
