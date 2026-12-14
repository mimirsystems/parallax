// `edge_scroll` is ported from longbridge/gpui-kit crates/base/src/auto_scroll.rs @ 57db94a (`AutoScroll::compute_delta`
// and its test). Copyright 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE. Dropped: its timer
// task and shared delta (the list ticks once per drawn frame while a drag is near an edge), `last_drag_position`.
// The drop rule (the dragged row's edge passing a neighbour's centre) and the moving neighbours follow Flutter's
// `ReorderableListView` (packages/flutter/lib/src/widgets/reorderable_list.dart @ 3.50.1). Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE.

//! Reordering rows by drag as data: one [`Reorder`] state, where the dragged row would land ([`landing`]), how far
//! each row moves out of its way ([`Reorder::shift`]), and the edge auto-scroll speed ([`edge_scroll`]). `List`
//! sections and `VirtualList` drive it (docs/widgets-lists.md).

use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, Bounds, Context, DispatchPhase, Entity, IntoElement, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, SharedString, Styled as _, Window, actions, canvas, div, px,
};

use crate::pointer::Holder;

/// A reorder drag.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Reorder {
    /// No row is being moved.
    #[default]
    Idle,
    /// Row `from` follows the pointer, grabbed at `grab` (window px) and now at `pointer`.
    Dragging {
        from: usize,
        grab: Point<Pixels>,
        pointer: Point<Pixels>,
    },
    /// The row just dropped at `to` still sits `residual` px from its new place; it slides there next frame.
    Landing { to: usize, residual: Pixels },
}

/// How a row moves this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shift {
    /// Stays in its place (or goes back to it).
    Rest,
    /// Follows the pointer: this far from its place, set directly.
    Follow(Pixels),
    /// Moves out of the dragged row's way, animated, to this far from its place.
    Aside(Pixels),
    /// Just dropped: starts this far from its new place and slides into it.
    Land(Pixels),
}

/// Where the dragged row `from` lands when its top is `dragged_top` (window px), among the rows at `slots` (this
/// frame's bounds, by index): a row below its place is passed once the dragged row's bottom edge crosses that row's
/// centre, a row above once its top edge does (`SliverReorderableList`'s gap moves at an item's middle). The result
/// is the index it takes once removed and re-inserted.
pub fn landing(from: usize, dragged_top: Pixels, slots: &[Bounds<Pixels>]) -> usize {
    let Some(dragged) = slots.get(from) else {
        return from;
    };
    let dragged_bottom = dragged_top + dragged.size.height;
    let above = slots
        .iter()
        .enumerate()
        .filter(|(index, slot)| match *index < from {
            true => slot.center().y <= dragged_top,
            false => *index > from && slot.center().y < dragged_bottom,
        })
        .count();
    above.min(slots.len().saturating_sub(1))
}

impl Reorder {
    /// The landing index while dragging.
    pub fn target(&self, slots: &[Bounds<Pixels>]) -> Option<(usize, usize)> {
        match *self {
            Reorder::Dragging {
                from,
                grab,
                pointer,
            } => {
                let top = slots.get(from)?.top() + (pointer.y - grab.y);
                Some((from, landing(from, top, slots)))
            }
            Reorder::Idle | Reorder::Landing { .. } => None,
        }
    }

    /// How row `index` moves this frame: the dragged one follows the pointer, the ones between its place and its
    /// landing make room by its height, a just-dropped one lands.
    pub fn shift(&self, index: usize, slots: &[Bounds<Pixels>]) -> Shift {
        match (*self, self.target(slots)) {
            (Reorder::Dragging { grab, pointer, .. }, Some((from, _))) if index == from => {
                Shift::Follow(pointer.y - grab.y)
            }
            (Reorder::Dragging { .. }, Some((from, to))) => {
                let height = slots.get(from).map_or(px(0.), |slot| slot.size.height);
                match (from < to, index) {
                    (true, i) if i > from && i <= to => Shift::Aside(-height),
                    (false, i) if i >= to && i < from => Shift::Aside(height),
                    _ => Shift::Rest,
                }
            }
            (Reorder::Landing { to, residual }, _) if index == to => Shift::Land(residual),
            _ => Shift::Rest,
        }
    }

    /// Drops the dragged row: the (from, to) move to report, and the landing state (the row's offset from its new
    /// place). Nothing when not dragging or when it lands where it started.
    pub fn drop(&self, slots: &[Bounds<Pixels>]) -> (Option<(usize, usize)>, Reorder) {
        let (Reorder::Dragging { grab, pointer, .. }, Some((from, to))) =
            (*self, self.target(slots))
        else {
            return (None, Reorder::Idle);
        };
        let (Some(start), Some(end)) = (slots.get(from), slots.get(to)) else {
            return (None, Reorder::Idle);
        };
        // The row's top now, minus where its new place's top will be: the slot it takes, adjusted by its own height
        // when it moves down (the rows above it closed up).
        let now = start.top() + (pointer.y - grab.y);
        let place = match to > from {
            true => end.bottom() - start.size.height,
            false => end.top(),
        };
        let landing = Reorder::Landing {
            to,
            residual: now - place,
        };
        match from == to {
            true => (None, landing),
            false => (Some((from, to)), landing),
        }
    }
}

/// The edge auto-scroll speed for a drag at window y `y` over a viewport at `bounds`, px per frame (positive scrolls
/// toward the bottom), or `None` away from the edges: it starts 16 px inside an edge at 12 px and ramps to 64 px
/// 80 px past it (gpui-kit's `AutoScroll::compute_delta`).
pub fn edge_scroll(y: Pixels, bounds: Bounds<Pixels>) -> Option<Pixels> {
    const MIN_SPEED: f32 = 12.0;
    const MAX_SPEED: f32 = 64.0;
    // Trigger starts this far inside the bounds so scrolling works even in full-screen where the mouse can't travel
    // far outside the element.
    const INNER_ZONE: f32 = 16.0;
    // Distance from the bounds edge to reach MAX_SPEED.
    const OUTER_RAMP: f32 = 80.0;

    let bottom_trigger = bounds.bottom() - px(INNER_ZONE);
    let top_trigger = bounds.top() + px(INNER_ZONE);
    let speed = |past: Pixels| {
        let t = (past / px(INNER_ZONE + OUTER_RAMP)).min(1.0);
        px(MIN_SPEED + t * (MAX_SPEED - MIN_SPEED))
    };
    match (y > bottom_trigger, y < top_trigger) {
        (true, _) => Some(speed(y - bottom_trigger)),
        (_, true) => Some(-speed(top_trigger - y)),
        (false, false) => None,
    }
}

actions!(
    list,
    [
        /// Moves the focused or highlighted row one place up (Alt+Up / Option+Up).
        MoveRowUp,
        /// Moves the focused or highlighted row one place down (Alt+Down / Option+Down).
        MoveRowDown
    ]
);

/// Where the rows of one reorderable group were drawn this frame, by index; `None` for a row not drawn (scrolled out
/// of a virtual list).
pub type Slots = Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>;

/// The slots with each undrawn row's place guessed from its drawn neighbours (rows above the first drawn one stack
/// above it, rows below the last drawn one below it), so a drag across a virtual list's edge lands in order.
pub fn filled(slots: &[Option<Bounds<Pixels>>]) -> Vec<Bounds<Pixels>> {
    let drawn: Vec<(usize, Bounds<Pixels>)> = slots
        .iter()
        .enumerate()
        .filter_map(|(index, slot)| slot.map(|slot| (index, slot)))
        .collect();
    let (Some(&(first, top)), Some(&(last, bottom))) = (drawn.first(), drawn.last()) else {
        return Vec::new();
    };
    slots
        .iter()
        .enumerate()
        .map(|(index, slot)| match (slot, index < first) {
            (Some(slot), _) => *slot,
            (None, true) => {
                let mut slot = top;
                slot.origin.y -= top.size.height * (first - index) as f32;
                slot
            }
            (None, false) => {
                let mut slot = bottom;
                slot.origin.y += bottom.size.height * index.saturating_sub(last) as f32;
                slot
            }
        })
        .collect()
}

/// The app's handler for a move: (from, to), `to` being the index the row ends up at.
pub type OnReorder = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;

/// One reorderable group's drag (a list section, or a virtual list's section): its state, where its rows are.
pub struct ReorderState {
    pub(crate) reorder: Reorder,
    pub(crate) slots: Slots,
    /// Whose the last drag is.
    by: Holder,
}

impl ReorderState {
    pub(crate) fn new() -> Self {
        Self {
            reorder: Reorder::Idle,
            slots: Rc::default(),
            by: Holder::Mouse,
        }
    }

    /// Whether the pointer being dispatched may grab a row: no other one drags.
    pub(crate) fn open(&self, window: &Window) -> bool {
        !self.is_dragging() || !self.by.blocks(window)
    }

    /// Whether the drag is that pointer's.
    pub(crate) fn is_own(&self, window: &Window) -> bool {
        self.is_dragging() && self.by == Holder::current(window)
    }

    /// A row's grip was grabbed at `pointer`.
    pub(crate) fn grab(
        &mut self,
        index: usize,
        pointer: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open(window) {
            return;
        }
        self.by = Holder::current(window);
        self.reorder = Reorder::Dragging {
            from: index,
            grab: pointer,
            pointer,
        };
        cx.notify();
    }

    /// The pointer moved while dragging.
    pub(crate) fn drag_to(&mut self, pointer: Point<Pixels>, cx: &mut Context<Self>) {
        if let Reorder::Dragging { from, grab, .. } = self.reorder {
            self.reorder = Reorder::Dragging {
                from,
                grab,
                pointer,
            };
            cx.notify();
        }
    }

    /// The pointer let go: the move to report, if the row changed place.
    pub(crate) fn release(&mut self, cx: &mut Context<Self>) -> Option<(usize, usize)> {
        let slots = filled(&self.slots.borrow());
        let (moved, landing) = self.reorder.drop(&slots);
        self.reorder = landing;
        cx.notify();
        moved
    }

    /// How row `index` moves this frame. A landing is consumed by its row.
    pub(crate) fn shift(&mut self, index: usize) -> Shift {
        let slots = filled(&self.slots.borrow());
        let shift = self.reorder.shift(index, &slots);
        if matches!(shift, Shift::Land(_)) {
            self.reorder = Reorder::Idle;
        }
        shift
    }

    pub(crate) fn is_dragging(&self) -> bool {
        matches!(self.reorder, Reorder::Dragging { .. })
    }

    pub(crate) fn pointer(&self) -> Option<Point<Pixels>> {
        match self.reorder {
            Reorder::Dragging { pointer, .. } => Some(pointer),
            Reorder::Idle | Reorder::Landing { .. } => None,
        }
    }
}

/// While a mouse drags a row, follows it anywhere in the window and drops it on release (a finger's drag reaches
/// the grip's own listener). `scroll` runs each frame of the drag with the pointer, for the edge auto-scroll.
pub(crate) fn drag_layer(
    state: Entity<ReorderState>,
    on_reorder: OnReorder,
    scroll: impl Fn(Point<Pixels>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    canvas(
        {
            let state = state.clone();
            move |_, window, cx| {
                if let Some(pointer) = state.read(cx).pointer() {
                    scroll(pointer, window, cx);
                    window.request_animation_frame();
                }
            }
        },
        move |_, _, window, _| {
            let moving = state.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && moving.read(cx).is_own(window) {
                    moving.update(cx, |state, cx| state.drag_to(event.position, cx));
                }
            });
            let (ending, on_reorder) = (state.clone(), on_reorder.clone());
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && ending.read(cx).is_own(window) {
                    release(&ending, &on_reorder, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Ends a drag and reports the move to the app.
pub(crate) fn release(
    state: &Entity<ReorderState>,
    on_reorder: &OnReorder,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some((from, to)) = state.update(cx, |state, cx| state.release(cx)) {
        on_reorder(from, to, window, cx);
    }
}

/// What a reorderable row needs from its group: its index, how it moves, and the group to tell.
#[derive(Clone)]
pub(crate) struct RowReorder {
    pub index: usize,
    pub count: usize,
    pub shift: Shift,
    pub state: Entity<ReorderState>,
    pub on_reorder: OnReorder,
    pub labels: [SharedString; 2],
}

/// The grip's three lines, as a slot-free default handle; `div` so the row can style and hit-test it.
pub(crate) fn grip_lines(
    width: Pixels,
    stroke: Pixels,
    gap: Pixels,
    color: gpui::Hsla,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(gap)
        .children((0..3).map(move |_| div().w(width).h(stroke).bg(color)))
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    /// Five 40 px rows from y = 0.
    fn slots() -> Vec<Bounds<Pixels>> {
        (0..5)
            .map(|index| {
                Bounds::new(
                    point(px(0.), px(40. * index as f32)),
                    size(px(100.), px(40.)),
                )
            })
            .collect()
    }

    fn dragging(from: usize, dy: f32) -> Reorder {
        Reorder::Dragging {
            from,
            grab: point(px(50.), px(10.)),
            pointer: point(px(50.), px(10. + dy)),
        }
    }

    /// Where a drag lands: its centre past a neighbour's centre takes that neighbour's place.
    #[test]
    fn landing_follows_the_dragged_centre() {
        let slots = slots();
        // (name, from, dragged by, landing)
        let rows = [
            ("unmoved", 1, 0., 1),
            ("short of the next centre", 1, 15., 1),
            ("past the next centre", 1, 25., 2),
            ("two rows down", 0, 85., 2),
            ("up one", 3, -25., 2),
            ("past the top", 2, -200., 0),
            ("past the bottom", 2, 400., 4),
        ];
        for (name, from, dy, to) in rows {
            assert_eq!(
                dragging(from, dy).target(&slots),
                Some((from, to)),
                "{name}"
            );
        }
    }

    /// Who moves: the dragged row follows, the rows it passed make room by its height, the rest stay.
    #[test]
    fn rows_make_room_for_the_dragged_one() {
        let slots = slots();
        let down = dragging(1, 85.); // lands at 3
        let up = dragging(3, -85.); // lands at 1
        let rows = [
            (
                "down: the dragged row follows",
                down,
                1,
                Shift::Follow(px(85.)),
            ),
            (
                "down: a passed row moves up",
                down,
                2,
                Shift::Aside(px(-40.)),
            ),
            (
                "down: the landing row moves up",
                down,
                3,
                Shift::Aside(px(-40.)),
            ),
            ("down: a row past it stays", down, 4, Shift::Rest),
            ("down: a row above stays", down, 0, Shift::Rest),
            ("up: a passed row moves down", up, 2, Shift::Aside(px(40.))),
            (
                "up: the landing row moves down",
                up,
                1,
                Shift::Aside(px(40.)),
            ),
            ("idle", Reorder::Idle, 2, Shift::Rest),
            (
                "landing",
                Reorder::Landing {
                    to: 2,
                    residual: px(5.),
                },
                2,
                Shift::Land(px(5.)),
            ),
        ];
        for (name, reorder, index, shift) in rows {
            assert_eq!(reorder.shift(index, &slots), shift, "{name}");
        }
    }

    /// A drop reports (from, to) and how far the row sits from its new place.
    #[test]
    fn a_drop_reports_the_move_and_lands() {
        let slots = slots();
        // (name, drag, reported move, landing index, residual)
        let rows = [
            (
                "down two, 5 px past the slot",
                dragging(1, 85.),
                Some((1, 3)),
                3,
                px(5.),
            ),
            (
                "up two, 5 px past the slot",
                dragging(3, -85.),
                Some((3, 1)),
                1,
                px(-5.),
            ),
            ("back where it was", dragging(2, 10.), None, 2, px(10.)),
        ];
        for (name, reorder, moved, to, residual) in rows {
            let (reported, landing) = reorder.drop(&slots);
            assert_eq!(reported, moved, "{name}");
            assert_eq!(landing, Reorder::Landing { to, residual }, "{name}");
        }
        assert_eq!(Reorder::Idle.drop(&slots), (None, Reorder::Idle));
    }

    /// gpui-kit's `delta_uses_dead_zone_and_symmetric_edge_ramps`.
    #[test]
    fn delta_uses_dead_zone_and_symmetric_edge_ramps() {
        let bounds = Bounds::new(point(px(0.), px(100.)), size(px(200.), px(100.)));
        assert_eq!(edge_scroll(px(150.), bounds), None);
        let top = edge_scroll(px(80.), bounds).expect("near the top");
        let bottom = edge_scroll(px(220.), bounds).expect("near the bottom");
        assert_eq!(top, -bottom);
        assert!(top < px(-12.));
    }

    /// Rows a virtual list did not draw take places stacked beyond the drawn ones, in order.
    #[test]
    fn undrawn_rows_stack_beyond_the_drawn_ones() {
        let row = |y: f32| Some(Bounds::new(point(px(0.), px(y)), size(px(100.), px(40.))));
        let slots = [None, row(0.), row(40.), None, None];
        let tops: Vec<f32> = filled(&slots)
            .iter()
            .map(|slot| f32::from(slot.top()))
            .collect();
        assert_eq!(tops, [-40., 0., 40., 80., 120.]);
        assert!(filled(&[None, None]).is_empty());
    }
}
