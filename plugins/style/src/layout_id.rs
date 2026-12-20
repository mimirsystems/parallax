//! Shared-element and layout morphs inside a page: Framer Motion's `layoutId` and `layout` props, CSS's
//! `view-transition-name`. An element with a layout id that is painted somewhere new (it moved, it resized, or another
//! element with the same id replaced it in the same frame) morphs there from where the id was last painted: FLIP, as
//! Framer does.
//!
//! How (docs/plugin-style.md): the id's painted bounds are recorded every frame in the window's bounds history (fork
//! patch 0096, `Window::record_bounds`). That history keeps one frame only, so an id nobody painted last frame is
//! forgotten: no stale entries. Each element keeps its morph (one [`Motion`] per edge, the layout it heads to) in
//! GPUI's keyed element state, dropped when the element stops rendering. Edges animate apart, so an edge whose
//! target stays put stays exactly still, even across retargets; the edge leading the travel may run a faster
//! transition than the trailing one (parallax-motion's `span`, the widgets' tab-bar pill rule). A move only offsets the element in prepaint,
//! so its hitboxes move with it. A size change lays the element out again, every frame of the morph, at the morph's
//! size over an empty slot of its new layout's size: real sizes, so a pill's corners stay round and text reflows,
//! where Framer's scale FLIP needs border-radius correction and squashes text (see [`Draw`]). A window resize
//! jumps every morph to its new layout instead of animating (Framer's `updateBlockedByResize`). A morph inside another
//! works in its nearest morphing ancestor's space (`MorphFrames`), so the ancestor's offset isn't animated twice.

use std::{mem, sync::Arc};

use parallax::gpui::Point;
use parallax::gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, Global, GlobalElementId,
    InspectorElementId, InteractiveElement, Interactivity, IntoElement, LayoutId, Length,
    ParentElement, Pixels, Refineable, Size, StatefulInteractiveElement, Style, StyleRefinement,
    Styled, Window, point, px,
};
use parallax::motion::span::Span;
use parallax::motion::{Motion, MotionKind, ReduceMotion, Spring, Transition};
use parallax::widgets::{ActiveTheme, Theme};

/// Shared-element and layout morphs for any styled element (`div`, `svg`, `img`, a `Stateful<Div>`).
pub trait LayoutIdExt: IntoElement<Element: Styled> + Sized {
    /// Framer's `layoutId`, CSS's `view-transition-name`: elements with this id morph into each other. Render the id
    /// on a new element (in another parent) in the same frame the old one goes, and the new one morphs from where the
    /// old one was painted; the same element moving or resizing morphs too. The id is window-wide: make it unique in
    /// the window (`format!("{list}-pill")` scopes it as Framer's `LayoutGroup` does).
    ///
    /// ```ignore
    /// // Framer: {selected && <motion.div layoutId="pill" className="absolute inset-0 rounded-full bg-sky-500" />}
    /// tab.when(selected, |tab| tab.child(div().layout_id("pill").absolute().inset_0().rounded_full().bg(sky)))
    /// ```
    fn layout_id(self, id: impl Into<ElementId>) -> LayoutMorph<Self> {
        let id = id.into();
        // Named apart from motion's `layout` and hero ids, which share the window's bounds history.
        let key = ElementId::NamedChild(Arc::new(id.clone()), "layout-id".into());
        LayoutMorph::new(Sharing::Shared(key), id, self)
    }

    /// Framer's `layout` prop: this element morphs to each new position and size it is laid out at. `id` keeps its
    /// state across frames among its siblings; nothing else shares it (use [`Self::layout_id`] for that).
    ///
    /// ```ignore
    /// // Framer: <motion.div layout style={{ width: open ? 320 : 120 }} />
    /// div().morph_layout("panel").w(px(if open { 320. } else { 120. }))
    /// ```
    fn morph_layout(self, id: impl Into<ElementId>) -> LayoutMorph<Self> {
        LayoutMorph::new(Sharing::Own, id.into(), self)
    }
}

impl<E: IntoElement<Element: Styled>> LayoutIdExt for E {}

/// Whether a morph is found again by id in other parents.
#[derive(Clone)]
enum Sharing {
    /// Recorded under this bounds-history key; a new element with it starts where the key was painted last frame.
    Shared(ElementId),
    /// Its own element state only: a new element starts at rest.
    Own,
}

/// An element that morphs to its new layout (see [`LayoutIdExt`]). Style it before or after: this forwards `Styled`,
/// `ParentElement` and the interactive traits to it.
pub struct LayoutMorph<E> {
    id: ElementId,
    sharing: Sharing,
    transition: Option<Transition>,
    trailing: Option<Transition>,
    reduce_motion: Option<ReduceMotion>,
    child: E,
}

impl<E> LayoutMorph<E> {
    fn new(sharing: Sharing, id: ElementId, child: E) -> Self {
        LayoutMorph {
            id,
            sharing,
            transition: None,
            trailing: None,
            reduce_motion: None,
            child,
        }
    }

    /// Framer's `transition` for the morph: a `Spring` or `Timing`, read each time the layout changes. Unset: the
    /// theme's `motion.indicator` (what the widgets' tab pills and segment thumbs slide by), or `Spring::SNAPPY` with
    /// no theme set.
    ///
    /// ```ignore
    /// div().layout_id("pill").with_transition(Spring::GENTLE)   // Framer: transition={{ type: "spring" }}
    /// ```
    pub fn with_transition(mut self, transition: impl Into<Transition>) -> Self {
        self.transition = Some(transition.into());
        self
    }

    /// The transition of the edges trailing the travel (on each axis, the edge away from where the element heads);
    /// the leading edges run [`Self::with_transition`]'s. A slower trailing edge stretches the element as it goes,
    /// as the widgets' tab-bar pill does with `parallax::motion::span::trailing(&leading)` (15% slower). Unset: every edge
    /// runs the same transition.
    pub fn with_trailing_transition(mut self, transition: impl Into<Transition>) -> Self {
        self.trailing = Some(transition.into());
        self
    }

    /// How the morph answers the OS reduce-motion setting (Framer's `MotionConfig reducedMotion`); reduced, it jumps.
    /// Unset: the theme's `motion.reduce_motion`, or `System` with no theme set. Read when the element first appears.
    pub fn with_reduce_motion(mut self, reduce_motion: ReduceMotion) -> Self {
        self.reduce_motion = Some(reduce_motion);
        self
    }
}

impl<E: IntoElement<Element: Styled>> IntoElement for LayoutMorph<E> {
    type Element = MorphElement;

    fn into_element(self) -> MorphElement {
        MorphElement {
            id: self.id,
            sharing: self.sharing,
            transition: self.transition,
            trailing: self.trailing,
            reduce_motion: self.reduce_motion,
            child: self.child.into_any_element(),
            style_of: |child| {
                child
                    .downcast_mut::<E::Element>()
                    .map(|element| element.style())
            },
        }
    }
}

impl<E: Styled> Styled for LayoutMorph<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.child.style()
    }
}

impl<E: ParentElement> ParentElement for LayoutMorph<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.child.extend(elements);
    }
}

impl<E: InteractiveElement> InteractiveElement for LayoutMorph<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.child.interactivity()
    }
}

impl<E: StatefulInteractiveElement> StatefulInteractiveElement for LayoutMorph<E> {}

/// A [`LayoutMorph`] being drawn.
pub struct MorphElement {
    id: ElementId,
    sharing: Sharing,
    transition: Option<Transition>,
    trailing: Option<Transition>,
    reduce_motion: Option<ReduceMotion>,
    child: AnyElement,
    /// The child's style, through its concrete type (it was built `Styled`).
    style_of: fn(&mut AnyElement) -> Option<&mut StyleRefinement>,
}

/// One element's morph across frames, in layout space (window bounds less the element offset, so scrolling is not a
/// move). `None` in the element state until it is first laid out.
struct Morph {
    /// Where it is painted: its horizontal and vertical spans, each moving by its two edges.
    axes: [Span; 2],
    /// The layout it heads to.
    target: Bounds<Pixels>,
    /// The window's viewport when last framed: a change is a window resize, which jumps instead of morphing.
    viewport: Size<Pixels>,
}

/// How far a painted size may differ from the layout's and still count as arrived: spans subtract f32 edges, so at
/// fractional positions (scale 1.25) they miss the layout's size by rounding error, and an exact compare never ends.
const SIZE_TOLERANCE: f32 = 0.01;

/// The layout origins of the morphs being prepainted, innermost last: mirrors GPUI's element-offset stack, and is empty
/// outside prepaint. A nested morph measures in the space of the top one, whose offset already moves it.
#[derive(Default)]
struct MorphFrames(Vec<Point<Pixels>>);

impl Global for MorphFrames {}

/// A rect's horizontal and vertical spans, `(start, end)` in pixels.
fn spans(rect: Bounds<Pixels>) -> [(f32, f32); 2] {
    [
        (rect.left().into(), rect.right().into()),
        (rect.top().into(), rect.bottom().into()),
    ]
}

impl Morph {
    /// Painted at `start`, heading there.
    fn new(start: Bounds<Pixels>, reduce_motion: ReduceMotion, viewport: Size<Pixels>) -> Self {
        Morph {
            axes: spans(start).map(|(from, to)| {
                Span::new([from, to].map(|edge| {
                    Motion::new(edge)
                        .with_kind(MotionKind::LayoutTransition)
                        .with_reduce_motion(reduce_motion)
                }))
            }),
            target: start,
            viewport,
        }
    }

    /// The rect painted this frame, ticked to it (asking for the next while it moves).
    fn sample(&mut self, window: &mut Window, cx: &App) -> Bounds<Pixels> {
        let [(left, right), (top, bottom)] =
            self.axes.each_mut().map(|axis| axis.sample(window, cx));
        Bounds::from_corners(point(px(left), px(top)), point(px(right), px(bottom)))
    }

    /// How this frame draws the child, ticked to this frame (asking for the next while it moves).
    fn draw(&mut self, window: &mut Window, cx: &App) -> Draw {
        let painted = self.sample(window, cx).size;
        let near = |a: Pixels, b: Pixels| f32::from(a - b).abs() <= SIZE_TOLERANCE;
        match near(painted.width, self.target.size.width)
            && near(painted.height, self.target.size.height)
        {
            true => Draw::InPlace,
            false => Draw::Resized {
                painted,
                slot: self.target.size,
            },
        }
    }

    /// Laid out at `target` this frame: if the layout moved, each axis heads to its new span, the edge leading the
    /// travel by `leading` and the other by `trailing` (parallax-motion's `Span`; an edge that stays put keeps
    /// still). Then ticks to this frame. Returns the rect to paint at.
    fn frame(
        &mut self,
        target: Bounds<Pixels>,
        transitions: impl FnOnce() -> (Transition, Transition),
        window: &mut Window,
        cx: &App,
    ) -> Bounds<Pixels> {
        let viewport = window.viewport_size();
        if viewport != self.viewport {
            for (axis, to) in self.axes.iter_mut().zip(spans(target)) {
                axis.set(to);
            }
            self.target = target;
            self.viewport = viewport;
        } else if target != self.target {
            let (leading, trailing) = transitions();
            for (axis, to) in self.axes.iter_mut().zip(spans(target)) {
                axis.to(to, &leading, &trailing);
            }
            self.target = target;
        }
        self.sample(window, cx)
    }
}

/// How a frame draws the child. To extend: a `Scaled` row could draw a resize as a non-uniform scale of the child laid
/// out in place (`Window::with_paint_transformation`, fork patch 0176: Framer's transform FLIP, no relayout per
/// frame), picked by `Morph::draw`; it would stretch corners and text, which the relayout keeps true.
#[derive(Clone, Copy)]
pub enum Draw {
    /// In its own layout slot, offset to where the morph has got to. A size change shows here for one frame (the frame
    /// the new layout is first seen) before the morph resizes it.
    InPlace,
    /// While the morph's size differs from the layout's: an empty slot laid out as the child would be, and the child
    /// laid out alone at the painted size.
    Resized {
        /// The size the morph has got to: the child's this frame.
        painted: Size<Pixels>,
        /// The layout's size when the morph last retargeted: the slot's size on an axis whose size is `auto`
        /// (content-sized, which the empty slot can't measure).
        slot: Size<Pixels>,
    },
}

impl Element for MorphElement {
    type RequestLayoutState = Draw;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI passes the id this element returns from `id()`, and the child is the `Styled` element type \
                  `into_element` boxed"
    )]
    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Draw) {
        let id = id.expect("MorphElement has an id");
        let draw = window.with_element_state(id, |morph: Option<Option<Morph>>, window| {
            let mut morph = morph.flatten();
            let draw = morph
                .as_mut()
                .map_or(Draw::InPlace, |morph| morph.draw(window, cx));
            (draw, morph)
        });
        match draw {
            // Layout-transparent, as upstream's `deferred`: the slot is the child's own.
            Draw::InPlace => (self.child.request_layout(window, cx), draw),
            Draw::Resized { painted, slot } => {
                let style = (self.style_of)(&mut self.child)
                    .expect("the child is the element type it was built as");
                // The slot: the child's own style (position, insets, margins, flex, size), so a size the app or the
                // parent changes mid-morph lays out now and prepaint retargets to it, as Framer does. An `auto` size
                // depends on content the empty slot doesn't have: it keeps the last target's.
                let mut slot_style = Style::default();
                slot_style.refine(style);
                let own = |length: Length, last: Pixels| match length {
                    Length::Auto => last.into(),
                    definite => definite,
                };
                slot_style.size = Size {
                    width: own(slot_style.size.width, slot.width),
                    height: own(slot_style.size.height, slot.height),
                };
                // The child alone, at the painted size: placed by prepaint, so no position or margins of its own.
                *style = StyleRefinement {
                    position: None,
                    inset: Default::default(),
                    margin: Default::default(),
                    min_size: Default::default(),
                    max_size: Default::default(),
                    aspect_ratio: None,
                    ..mem::take(style)
                }
                .w(painted.width)
                .h(painted.height);
                self.child
                    .layout_as_root(painted.map(AvailableSpace::Definite), window, cx);
                (window.request_layout(slot_style, [], cx), draw)
            }
        }
    }

    #[allow(
        clippy::expect_used,
        reason = "GPUI passes the id this element returns from `id()`"
    )]
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        draw: &mut Draw,
        window: &mut Window,
        cx: &mut App,
    ) {
        let id = id.expect("MorphElement has an id");
        let offset = window.element_offset();
        // The nearest morphing ancestor's layout origin: its offset already moves this element.
        let frame = cx
            .default_global::<MorphFrames>()
            .0
            .last()
            .copied()
            .unwrap_or_default();
        let target = Bounds::new(bounds.origin - offset - frame, bounds.size);
        // Where the shared id was painted last frame, in this element's layout space.
        let from = match &self.sharing {
            Sharing::Shared(key) => window
                .previous_bounds(key)
                .map(|rect| Bounds::new(rect.origin - offset - frame, rect.size)),
            Sharing::Own => None,
        };
        // Unset options follow the theme's motion tokens (the widgets' selection indicators), else these.
        let theme = Theme::try_global(cx).is_ok().then(|| &cx.theme().motion);
        let reduce_motion = self
            .reduce_motion
            .or(theme.map(|motion| motion.reduce_motion))
            .unwrap_or(ReduceMotion::System);
        let transitions = || {
            let leading = self
                .transition
                .clone()
                .or(theme.map(|motion| motion.indicator.clone()))
                .unwrap_or_else(|| Spring::SNAPPY.into());
            let trailing = self.trailing.clone().unwrap_or_else(|| leading.clone());
            (leading, trailing)
        };
        let painted = window.with_element_state(id, |morph: Option<Option<Morph>>, window| {
            let mut morph = morph.flatten().unwrap_or_else(|| {
                Morph::new(
                    from.unwrap_or(target),
                    reduce_motion,
                    window.viewport_size(),
                )
            });
            (morph.frame(target, transitions, window, cx), Some(morph))
        });
        if let Sharing::Shared(key) = &self.sharing {
            window.record_bounds(
                key.clone(),
                Bounds::new(painted.origin + frame + offset, painted.size),
            );
        }
        cx.default_global::<MorphFrames>().0.push(target.origin);
        match draw {
            Draw::InPlace => window.with_element_offset(painted.origin - target.origin, |window| {
                self.child.prepaint(window, cx);
            }),
            Draw::Resized { .. } => {
                self.child
                    .prepaint_at(painted.origin + frame + offset, window, cx);
            }
        }
        cx.default_global::<MorphFrames>().0.pop();
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut Draw,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
