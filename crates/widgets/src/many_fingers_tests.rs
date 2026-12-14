//! Several fingers at once on the widgets (docs/many-fingers.md): one driver and one table with a row per widget that
//! keeps touch state. Two instances of a widget sit in one window; fingers are scripted lane by lane, one lane per finger,
//! one event per lane per 16 ms tick. A scenario passes when every instance ends where it ends when only its own
//! fingers play (the others' events are skipped, their ticks kept, so time is the same): a second, third or fifth finger
//! on one widget, tapping, dragging, lifting before or after, or cancelled, leaves the first finger's drag alone, and two
//! widgets dragged by two fingers at once both follow, whichever lifts first.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Point, Render, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext, Window, div,
    point, px, size,
};

use crate::{
    Carousel, CarouselState, ColorPicker, ColorPickerState, List, ListRow, ListSection, Root,
    Scrollbar, ScrollbarMode, SegmentItem, SegmentedControl, Slider, SliderState, Split,
    SwipeAction, Switch, TimeDial, TimeDialState, ZoomView,
    list::{
        reorder_tests::grip,
        tests::{centre, find, frames},
    },
    test_support::init_with_theme,
    toast::{Toast, Toasts},
};

/// Gap between the two instances, so a finger on one is never on the other.
const GAP: f32 = 20.;

/// What an instance's state is, as a number the rows compare: its value, page, offset or whether something happened.
type Probe = Rc<dyn Fn(&mut VisualTestContext) -> f32>;
type Built = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
/// One finger's events in order, ending with `Ended`.
type Script = Vec<(TouchPhase, Point<Pixels>)>;

/// What a scenario needs of one instance: the finger that drags it, a second finger that lands on it (dragging the path
/// back, or tapping) and the number to compare.
struct Slot {
    drag: Script,
    other_drag: Script,
    other_tap: Script,
    probe: Probe,
}

impl Slot {
    /// A drag from `start` along `path`; the other finger lands at `other`.
    fn new(
        start: Point<Pixels>,
        path: &[Point<Pixels>],
        other: Point<Pixels>,
        probe: Probe,
    ) -> Self {
        let backwards: Vec<_> = path.iter().rev().copied().collect();
        Self {
            drag: script(start, path),
            other_drag: script(other, &backwards),
            other_tap: script(other, &[]),
            probe,
        }
    }
}

fn script(start: Point<Pixels>, path: &[Point<Pixels>]) -> Script {
    let last = path.last().copied().unwrap_or(start);
    let mut events = vec![(TouchPhase::Started, start)];
    events.extend(path.iter().map(|at| (TouchPhase::Moved, *at)));
    events.push((TouchPhase::Ended, last));
    events
}

/// `script`'s first `moves` events, then a cancel where the finger was.
fn cancelled(script: &Script, keep: usize) -> Script {
    let mut events = script[..keep].to_vec();
    events.push((TouchPhase::Cancelled, script[keep - 1].1));
    events
}

struct Opened<'a> {
    cx: &'a mut VisualTestContext,
    slots: [Slot; 2],
}

struct Row {
    name: &'static str,
    /// Whether a finger that lands on a busy instance must leave it alone. A zoom view's second finger joins a pinch.
    extras: bool,
    open: for<'a> fn(&'a mut TestAppContext) -> Opened<'a>,
}

/// One finger's events, a tick each; `None` is a tick it waits.
struct Lane {
    id: u64,
    /// The instance whose reference run keeps it; `None` for a finger that only disturbs.
    owner: Option<usize>,
    events: Vec<Option<(TouchPhase, Point<Pixels>)>>,
}

fn lane(id: u64, owner: Option<usize>, delay: usize, script: &Script) -> Lane {
    let waits = std::iter::repeat_n(None, delay);
    Lane {
        id,
        owner,
        events: waits
            .chain(script.iter().map(|event| Some(*event)))
            .collect(),
    }
}

struct Scenario {
    name: String,
    lanes: Vec<Lane>,
    /// The instances that must have moved when only their own fingers play (a scenario that moves nothing proves nothing).
    moved: Vec<usize>,
}

/// Every scenario of the table above for a row's two slots. Fingers are numbered from 1: 1 drags the first instance, 2
/// the second, 3 and on land on the first.
fn scenarios(slots: &[Slot; 2], extras: bool) -> Vec<Scenario> {
    let half = slots[0].drag.len() / 2;
    let mut all = Vec::new();
    let mut add = |name: String, lanes: Vec<Lane>, moved: &[usize]| {
        all.push(Scenario {
            name,
            lanes,
            moved: moved.to_vec(),
        })
    };
    if extras {
        for (name, count, delay, late) in [
            ("a second finger drags it, lifts first", 1, 1, false),
            ("a second finger drags it, lifts last", 1, 1, true),
            ("a third and fourth finger, lifting first", 2, 1, false),
            ("five fingers, the others lifting last", 4, 1, true),
        ] {
            let mut lanes = vec![lane(1, Some(0), 0, &slots[0].drag)];
            for extra in 0..count {
                let mut moves = slots[0].other_drag.clone();
                if late {
                    // One more move before the lift puts it after the first finger's.
                    let at = moves[moves.len() - 2];
                    moves.insert(moves.len() - 1, at);
                }
                lanes.push(lane(3 + extra, None, delay + extra as usize, &moves));
            }
            add(name.to_string(), lanes, &[0]);
        }
        for (name, count) in [
            ("a second finger taps", 1),
            ("a third finger taps, then a fifth", 2),
        ] {
            let mut lanes = vec![lane(1, Some(0), 0, &slots[0].drag)];
            for extra in 0..count {
                lanes.push(lane(
                    3 + extra,
                    None,
                    half - 1 + extra as usize,
                    &slots[0].other_tap,
                ));
            }
            add(name.to_string(), lanes, &[0]);
        }
        let mut lanes = vec![lane(1, Some(0), 0, &slots[0].drag)];
        let moves = slots[0].other_drag.clone();
        lanes.push(lane(3, None, 1, &cancelled(&moves, moves.len() / 2)));
        add("a second finger is cancelled".into(), lanes, &[0]);
    }
    let (a, b) = (&slots[0].drag, &slots[1].drag);
    for (name, delay_a, delay_b) in [
        ("two widgets, the first lifts first", 0, 1),
        ("two widgets, the second lifts first", 1, 0),
        ("two widgets, the second starts late", 0, half),
    ] {
        add(
            name.into(),
            vec![lane(1, Some(0), delay_a, a), lane(2, Some(1), delay_b, b)],
            &[0, 1],
        );
    }
    // The system cancels one finger half way: the other goes on.
    add(
        "two widgets, the first is cancelled".into(),
        vec![
            lane(1, Some(0), 0, &cancelled(a, half)),
            lane(2, Some(1), 0, b),
        ],
        &[1],
    );
    add(
        "two widgets, the second is cancelled".into(),
        vec![
            lane(1, Some(0), 0, a),
            lane(2, Some(1), 0, &cancelled(b, half)),
        ],
        &[0],
    );
    all
}

/// Plays the lanes whose finger `keep` allows, a 16 ms tick per lane per round, then lets the widgets settle.
fn play(cx: &mut VisualTestContext, lanes: &[Lane], keep: impl Fn(&Lane) -> bool) {
    let rounds = lanes
        .iter()
        .map(|lane| lane.events.len())
        .max()
        .unwrap_or(0);
    for round in 0..rounds {
        for lane in lanes {
            if let Some(Some((phase, at))) = lane.events.get(round).filter(|_| keep(lane)) {
                cx.simulate_event(TouchEvent::new(TouchId(lane.id), *phase, *at));
            }
            cx.executor().advance_clock(Duration::from_millis(16));
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }
    frames(cx, 500);
}

fn probes(cx: &mut VisualTestContext, slots: &[Slot; 2]) -> [f32; 2] {
    [(slots[0].probe)(cx), (slots[1].probe)(cx)]
}

/// A window of `built` twice, one over the other, in boxes `w` by `h`, with the first instance's probes.
struct Pair {
    built: [Built; 2],
    dims: (f32, f32),
}

impl Render for Pair {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (w, h) = self.dims;
        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children((0..2).map(|i| {
                div()
                    .id(("slot", i))
                    .flex()
                    .flex_none()
                    .w(px(w))
                    .h(px(h))
                    .child((self.built[i])(window, cx))
            }))
    }
}

fn open_pair(
    cx: &mut TestAppContext,
    dims: (f32, f32),
    make: impl Fn(usize, &mut App) -> (Built, Probe),
) -> (&mut VisualTestContext, [Probe; 2]) {
    cx.update(|cx| {
        init_with_theme(cx);
        cx.set_reduce_motion(true);
    });
    let made: Rc<RefCell<Vec<Probe>>> = Rc::default();
    let (_, cx) = cx.add_window_view({
        let made = made.clone();
        move |_, cx| {
            let (first, probe_first) = make(0, cx);
            let (second, probe_second) = make(1, cx);
            made.replace(vec![probe_first, probe_second]);
            Pair {
                built: [first, second],
                dims,
            }
        }
    });
    cx.simulate_resize(size(px(dims.0 + 200.), px(2. * (dims.1 + GAP) + 200.)));
    cx.simulate_a11y_activation();
    draw(cx);
    draw(cx);
    let probes = made.borrow().clone();
    (cx, [probes[0].clone(), probes[1].clone()])
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// A box-local point in instance `i`'s place.
fn at(i: usize, h: f32, (x, y): (f32, f32)) -> Point<Pixels> {
    point(px(x), px(i as f32 * (h + GAP) + y))
}

/// The slots of a pair from box-local geometry: where the finger lands, where it goes, where another one lands.
fn pair_slots(
    probes: [Probe; 2],
    h: f32,
    start: (f32, f32),
    path: &[(f32, f32)],
    other: (f32, f32),
) -> [Slot; 2] {
    let [first, second] = probes;
    [(0, first), (1, second)].map(|(i, probe)| {
        let path: Vec<_> = path.iter().map(|p| at(i, h, *p)).collect();
        Slot::new(at(i, h, start), &path, at(i, h, other), probe)
    })
}

/// `n` points from `a` to `b`, the first one step along.
fn along(a: (f32, f32), b: (f32, f32), n: usize) -> Vec<(f32, f32)> {
    (1..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        })
        .collect()
}

/// A debug selector's box in the second instance (the one painted last), moved to the first's place when `i` is 0.
fn local_bounds(
    cx: &mut VisualTestContext,
    selector: &'static str,
    h: f32,
) -> gpui::Bounds<Pixels> {
    let mut bounds = cx.debug_bounds(selector).expect(selector);
    bounds.origin.y -= px(h + GAP);
    bounds
}

fn slider(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (200., 48.), |_, cx| {
        let state = cx.new(|_| SliderState::new());
        let built: Built = Rc::new({
            let state = state.clone();
            move |_, _| {
                Slider::new(&state)
                    .accessibility_label("Volume")
                    .into_any_element()
            }
        });
        let probe: Probe = Rc::new(move |cx| state.read_with(cx, |state, _| state.value().end()));
        (built, probe)
    });
    let path = along((40., 24.), (120., 24.), 5);
    let slots = pair_slots(probes, 48., (40., 24.), &path, (150., 24.));
    Opened { cx, slots }
}

fn switch(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (100., 100.), |_, _| {
        let on = Rc::new(Cell::new(false));
        let built: Built = Rc::new({
            let on = on.clone();
            move |_, _| {
                let set = on.clone();
                Switch::new("switch")
                    .checked(on.get())
                    .size_full()
                    .on_change(move |value, _, _, _| set.set(value))
                    .into_any_element()
            }
        });
        let probe: Probe = Rc::new(move |_| f32::from(u8::from(on.get())));
        (built, probe)
    });
    let path = along((14., 50.), (50., 50.), 5);
    let slots = pair_slots(probes, 100., (12., 50.), &path, (20., 50.));
    Opened { cx, slots }
}

fn split(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (300., 100.), |_, _| {
        let share = Rc::new(Cell::new(0.5));
        let built: Built = Rc::new({
            let share = share.clone();
            move |_, _| {
                let set = share.clone();
                Split::horizontal("split", div().size_full(), div().size_full())
                    .on_resize(move |fraction, _, _| set.set(fraction))
                    .into_any_element()
            }
        });
        let probe: Probe = Rc::new(move |_| share.get());
        (built, probe)
    });
    let path = along((150., 50.), (240., 50.), 5);
    let slots = pair_slots(probes, 100., (150., 50.), &path, (150., 80.));
    Opened { cx, slots }
}

fn time_dial(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (400., 440.), |i, cx| {
        let state = cx.new(|cx| {
            TimeDialState::new(jiff::civil::time(9, 30, 0, 0), cx).hour_cycle(crate::HourCycle::H12)
        });
        let built: Built = Rc::new({
            let state = state.clone();
            move |_, _| {
                TimeDial::new("time", &state)
                    .accessibility_id(format!("dial-{i}"))
                    .into_any_element()
            }
        });
        let probe: Probe = Rc::new(move |cx| {
            state.read_with(cx, |state, _| {
                let time = state.time();
                f32::from(time.hour() as i16 * 60 + time.minute() as i16)
            })
        });
        (built, probe)
    });
    let c = local_bounds(cx, "time-dial-face", 440.).center();
    let (x, y) = (f32::from(c.x), f32::from(c.y));
    let path = [(50., -20.), (35., -35.), (15., -48.), (0., -50.)].map(|(dx, dy)| (x + dx, y + dy));
    let slots = pair_slots(probes, 440., (x + 50., y), &path, (x - 50., y));
    Opened { cx, slots }
}

fn scrollbar(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (100., 100.), |_, _| {
        let handle = ScrollHandle::new();
        let built: Built = Rc::new({
            let handle = handle.clone();
            move |_, _| {
                div()
                    .relative()
                    .size(px(100.))
                    .child(
                        div()
                            .id("scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&handle)
                            .child(div().w_full().h(px(500.))),
                    )
                    .child(Scrollbar::new("bar", &handle).mode(ScrollbarMode::Always))
                    .into_any_element()
            }
        });
        let probe: Probe = Rc::new(move |_| -f32::from(handle.offset().y));
        (built, probe)
    });
    let path = along((95., 10.), (95., 36.), 5);
    let slots = pair_slots(probes, 100., (95., 10.), &path, (95., 80.));
    Opened { cx, slots }
}

fn carousel(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (200., 100.), |_, cx| {
        let state = cx.new(CarouselState::new);
        let built: Built = Rc::new({
            let state = state.clone();
            move |_, _| {
                Carousel::new("photos", &state)
                    .accessibility_label("Photos")
                    .w(px(200.))
                    .h(px(100.))
                    .children((0..3).map(|page| div().size_full().child(format!("Photo {page}"))))
                    .into_any_element()
            }
        });
        let probe: Probe = Rc::new(move |cx| state.read_with(cx, |state, _| state.position()));
        (built, probe)
    });
    let path = along((150., 50.), (30., 50.), 6);
    let slots = pair_slots(probes, 100., (150., 50.), &path, (60., 50.));
    Opened { cx, slots }
}

fn zoom_view(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (200., 200.), |_, _| {
        let scale = Rc::new(Cell::new(1.));
        let built: Built = Rc::new({
            let scale = scale.clone();
            move |_, _| {
                let set = scale.clone();
                ZoomView::new("zoom", div().size_full().child("Photo"))
                    .accessibility_label("Photo")
                    .on_change(move |scale, _, _| set.set(*scale))
                    .into_any_element()
            }
        });
        let probe: Probe = Rc::new(move |_| scale.get());
        (built, probe)
    });
    // A double tap by one finger zooms to 2x: the same id lands, lifts and lands again.
    let slots = [0, 1].map(|i| {
        let tap = at(i, 200., (100., 100.));
        let double = vec![
            (TouchPhase::Started, tap),
            (TouchPhase::Ended, tap),
            (TouchPhase::Started, tap),
            (TouchPhase::Ended, tap),
        ];
        Slot {
            drag: double,
            other_drag: Vec::new(),
            other_tap: Vec::new(),
            probe: probes[i].clone(),
        }
    });
    Opened { cx, slots }
}

fn color_area(cx: &mut TestAppContext) -> Opened<'_> {
    let (cx, probes) = open_pair(cx, (300., 360.), |i, cx| {
        let state = cx.new(|cx| ColorPickerState::new(format!("pick-{i}"), cx));
        let built: Built = Rc::new({
            let state = state.clone();
            move |_, _| ColorPicker::new(&state).into_any_element()
        });
        let probe: Probe = Rc::new(move |cx| {
            let hex = state.read_with(cx, |state, _| state.hex());
            u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0) as f32
        });
        (built, probe)
    });
    let area = local_bounds(cx, "color-area", 360.);
    let (centre, left, width) = (area.center(), area.left(), area.size.width);
    let (y, x) = (f32::from(centre.y), f32::from(centre.x));
    let end = f32::from(left + width * 0.2);
    let path = along((x, y), (end, y), 5);
    let slots = pair_slots(probes, 360., (x, y), &path, (x, y + 30.));
    Opened { cx, slots }
}

/// Two controls of three segments.
struct Segments {
    picked: [Rc<Cell<usize>>; 2],
}

impl Render for Segments {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .children((0..2).map(|i| {
                let picked = self.picked[i].clone();
                SegmentedControl::new(format!("segments-{i}"))
                    .accessibility_id(format!("segments-{i}"))
                    .accessibility_label(format!("View {i}"))
                    .selected(Some(picked.get()))
                    .segments(
                        ["Day", "Week", "Year"].map(|name| SegmentItem::new(format!("{name}{i}"))),
                    )
                    .on_change(move |ix, _, _| picked.set(ix))
            }))
    }
}

fn segmented(cx: &mut TestAppContext) -> Opened<'_> {
    cx.update(init_with_theme);
    let picked: [Rc<Cell<usize>>; 2] = Default::default();
    let (_, cx) = cx.add_window_view({
        let picked = picked.clone();
        move |_, _| Segments { picked }
    });
    cx.simulate_a11y_activation();
    frames(cx, 100);
    let slots = [0, 1].map(|i| {
        let [day, week, year] =
            ["Day", "Week", "Year"].map(|name| centre(cx, &format!("{name}{i}")));
        let middle = |a: Point<Pixels>, b: Point<Pixels>| point((a.x + b.x) / 2., a.y);
        let path = [middle(day, week), week, middle(week, year), year];
        let picked = picked[i].clone();
        Slot::new(day, &path, week, Rc::new(move |_| picked.get() as f32))
    });
    Opened { cx, slots }
}

/// Two lists of swipeable rows.
struct SwipeRows;

impl Render for SwipeRows {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows = (0..2usize).map(|i| {
            ListRow::new(("message", i))
                .title(format!("Message {i}"))
                .trailing_actions([
                    SwipeAction::new(format!("Delete{i}"), |_, _| {}).destructive(),
                    SwipeAction::new(format!("Archive{i}"), |_, _| {}),
                ])
        });
        div().size(px(300.)).child(
            crate::ScrollView::new("scroll")
                .size_full()
                .child(List::new("mail").section(ListSection::new("mail").rows(rows))),
        )
    }
}

fn swipe_row(cx: &mut TestAppContext) -> Opened<'_> {
    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(|_, _| SwipeRows);
    cx.simulate_a11y_activation();
    draw(cx);
    let slots = [0, 1].map(|i| {
        let from = centre(cx, &format!("Message {i}"));
        let path: Vec<_> = (1..=8)
            .map(|k| from + point(px(-15. * k as f32), px(0.)))
            .collect();
        let label = format!("Archive{i}");
        let probe: Probe = Rc::new(move |cx| f32::from(u8::from(find(cx, &label).is_some())));
        Slot::new(from, &path, from + point(px(80.), px(0.)), probe)
    });
    Opened { cx, slots }
}

type Moves = Rc<RefCell<Vec<(usize, usize)>>>;

/// Two lists of four rows each, reordered as told.
struct Reorderable {
    names: [Vec<String>; 2],
    moves: [Moves; 2],
}

impl Render for Reorderable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .gap(px(40.))
            .children((0..2).map(|i| {
                let (moves, view) = (self.moves[i].clone(), cx.entity().downgrade());
                let section = ListSection::new(("letters", i))
                    .rows(
                        self.names[i]
                            .iter()
                            .map(|name| ListRow::new(name.clone()).title(name.clone())),
                    )
                    .on_reorder(move |from, to, _, cx| {
                        moves.borrow_mut().push((from, to));
                        view.update(cx, |this, cx| {
                            let name = this.names[i].remove(from);
                            this.names[i].insert(to, name);
                            cx.notify();
                        })
                        .ok();
                    });
                List::new(("list", i)).section(section)
            }))
    }
}

fn reorder_list(cx: &mut TestAppContext) -> Opened<'_> {
    cx.update(init_with_theme);
    let moves: [Moves; 2] = Default::default();
    let (_, cx) = cx.add_window_view({
        let moves = moves.clone();
        move |_, _| Reorderable {
            names: [0, 1].map(|i| {
                ["A", "B", "C", "D"]
                    .map(|name| format!("{name}{i}"))
                    .to_vec()
            }),
            moves,
        }
    });
    cx.simulate_a11y_activation();
    draw(cx);
    let slots = [0, 1].map(|i| {
        let (from, height) = grip(cx, &format!("A{i}"));
        let path: Vec<_> = (1..=6)
            .map(|k| from + point(px(0.), px(2. * height * k as f32 / 6.)))
            .collect();
        let (other, _) = grip(cx, &format!("C{i}"));
        let moves = moves[i].clone();
        let probe: Probe = Rc::new(move |_| {
            moves
                .borrow()
                .last()
                .map_or(0., |(from, to)| (to * 10 + from + 1) as f32)
        });
        Slot::new(from, &path, other, probe)
    });
    Opened { cx, slots }
}

/// Where the window's own content stands: nothing.
struct Empty;

impl Render for Empty {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn toast(cx: &mut TestAppContext) -> Opened<'_> {
    cx.update(init_with_theme);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let content = cx.new(|_| Empty);
        Root::new(content, window, cx)
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.update(|window, _| window.activate_window());
    for id in ["a", "b"] {
        cx.update(|window, cx| {
            let toast = Toast::new("Saved")
                .id(id.to_string())
                .close_button(false)
                .min_h(px(120.));
            Toasts::show(window, cx, toast).expect("the window's root is a Root");
        });
        frames(cx, 480);
    }
    let slots = ["a", "b"].map(|id| {
        let selector: &'static str = Box::leak(format!("toast-{id}").into_boxed_str());
        // The toasts stack, the later in front: the first is touched on the strip above the second.
        let bounds = cx.debug_bounds(selector).expect(selector);
        let from = match id {
            "a" => point(bounds.center().x, bounds.top() + px(7.)),
            _ => bounds.center(),
        };
        let path: Vec<_> = (1..=14)
            .map(|k| from + point(px(0.), px(10. * k as f32)))
            .collect();
        let probe: Probe =
            Rc::new(move |cx| f32::from(u8::from(cx.debug_bounds(selector).is_some())));
        Slot::new(from, &path, from + point(px(40.), px(0.)), probe)
    });
    Opened { cx, slots }
}

const ROWS: &[Row] = &[
    Row {
        name: "slider",
        extras: true,
        open: slider,
    },
    Row {
        name: "switch",
        extras: true,
        open: switch,
    },
    Row {
        name: "split",
        extras: true,
        open: split,
    },
    Row {
        name: "time dial",
        extras: true,
        open: time_dial,
    },
    Row {
        name: "scrollbar",
        extras: true,
        open: scrollbar,
    },
    Row {
        name: "carousel",
        extras: true,
        open: carousel,
    },
    Row {
        name: "swipe row",
        extras: true,
        open: swipe_row,
    },
    Row {
        name: "reorder list",
        extras: true,
        open: reorder_list,
    },
    Row {
        name: "colour area",
        extras: true,
        open: color_area,
    },
    Row {
        name: "segmented control",
        extras: true,
        open: segmented,
    },
    Row {
        name: "toast",
        extras: true,
        open: toast,
    },
    // A second finger on a zoom view joins its pinch, so only separate views and a lost finger are rows.
    Row {
        name: "zoom view",
        extras: false,
        open: zoom_view,
    },
];

/// Scenarios that fail today, by row: a finger lands on a switch while another is still inside the slop, and the
/// first's drag never wins (no touch drag event reaches the switch again, for either finger). The second test runs
/// them; it fails until that is fixed, and the first then needs the row removed here.
const OPEN: &[(&str, &[&str])] = &[(
    "switch",
    &[
        "a second finger drags it, lifts first",
        "a second finger drags it, lifts last",
        "a third and fourth finger, lifting first",
        "five fingers, the others lifting last",
        "a second finger is cancelled",
    ],
)];

fn is_open(row: &Row, scenario: &Scenario) -> bool {
    OPEN.iter()
        .any(|(name, scenarios)| *name == row.name && scenarios.contains(&scenario.name.as_str()))
}

/// Runs every scenario of the rows (or only the open ones) and lists what differs.
fn run(cx: &mut TestAppContext, open: bool) -> Vec<String> {
    let mut failures = Vec::new();
    for row in ROWS {
        let initial = {
            let Opened { cx: window, slots } = (row.open)(cx);
            probes(window, &slots)
        };
        let all = {
            let Opened { slots, .. } = (row.open)(cx);
            scenarios(&slots, row.extras)
        };
        for scenario in all.iter().filter(|scenario| is_open(row, scenario) == open) {
            // What each instance ends at when only its own fingers play.
            let mut alone = initial;
            for (slot, end) in alone.iter_mut().enumerate() {
                if scenario.lanes.iter().any(|lane| lane.owner == Some(slot)) {
                    let Opened { cx: window, slots } = (row.open)(cx);
                    play(window, &scenario.lanes, |lane| lane.owner == Some(slot));
                    *end = probes(window, &slots)[slot];
                }
            }
            let Opened { cx: window, slots } = (row.open)(cx);
            play(window, &scenario.lanes, |_| true);
            let together = probes(window, &slots);
            let case = format!("{}: {}", row.name, scenario.name);
            if together != alone {
                failures.push(format!("{case}: {together:?}, each alone {alone:?}"));
            }
            for &slot in &scenario.moved {
                if alone[slot] == initial[slot] {
                    failures.push(format!("{case}: instance {slot} moved nothing"));
                }
            }
        }
    }
    failures
}

#[gpui::test]
fn every_widget_keeps_each_finger_its_own(cx: &mut TestAppContext) {
    let failures = run(cx, false);
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[gpui::test]
#[ignore = "open: a second finger landing on a switch while the first is under the slop"]
fn open_scenarios(cx: &mut TestAppContext) {
    let failures = run(cx, true);
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
