//! Kinds made of Rust, and a page of them.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;

use parallax::gpui::{
    App, Context, DragAxes, Entity, Global, InteractiveElement as _, IntoElement, MouseButton,
    NativeViewInputSupport, NativeViewPointerInput, ParentElement as _, PlatformInput, Render,
    SharedString, Styled as _, TestAppContext, VisualTestContext, Window, div, px, size,
};

use crate::{
    Error, Inlay, InlayCommandSender, InlayEventSender, InlayImplementedInRust, InlayKind,
    InlayKindSpec, InlayObjectKind, InlayViewKind, InlayViewSpec, LiveInlays, NativeObject,
    OffScreenPolicy, ScreenProximity, WireReader, WireValue,
};

/// What every view and object was told, oldest first, and a sender per one made.
#[derive(Clone, Default)]
pub struct World(Rc<RefCell<Told>>);

#[derive(Default)]
struct Told {
    log: Vec<String>,
    /// Pointer exits the view heard, separately: most tests don't watch them.
    exits: Vec<String>,
    /// By name: the kind's, and how many of it came before.
    made: Vec<(String, InlayEventSender)>,
    refuses: bool,
}

impl Global for World {}

impl World {
    pub fn log(&self, line: String) {
        self.0.borrow_mut().log.push(line);
    }
    pub fn exit(&self, line: String) {
        self.0.borrow_mut().exits.push(line);
    }
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.0.borrow_mut().log)
    }
    pub fn take_exits(&self) -> Vec<String> {
        std::mem::take(&mut self.0.borrow_mut().exits)
    }
    pub fn sender(&self, name: &str) -> InlayEventSender {
        let told = self.0.borrow();
        let (_, sender) = told.made.iter().find(|(made, _)| made == name).unwrap();
        sender.clone()
    }
    /// The OS makes nothing from here on, or makes things again.
    pub fn refuse(&self, refuses: bool) {
        self.0.borrow_mut().refuses = refuses;
    }
}

/// One view or object.
struct Fake {
    name: String,
    world: World,
    uses_input: bool,
}

fn make(kind: &'static str, sender: InlayEventSender, cx: &App) -> Result<Rc<Fake>, Error> {
    let world = cx.global::<World>().clone();
    if world.0.borrow().refuses {
        return Err(Error::CreationFailed(kind, "refused".into()));
    }
    let nth = world
        .0
        .borrow()
        .made
        .iter()
        .filter(|(name, _)| name.starts_with(kind))
        .count()
        + 1;
    let name = format!("{kind}{nth}");
    world.0.borrow_mut().made.push((name.clone(), sender));
    world.log(format!("{name} made"));
    Ok(Rc::new(Fake {
        name,
        world,
        uses_input: kind == "uses",
    }))
}

impl Fake {
    fn say(&self, what: impl std::fmt::Display) {
        self.world.log(format!("{} {what}", self.name));
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.say("gone");
    }
}

impl InlayImplementedInRust for Fake {
    // The test platform never looks at the view.
    fn native_view_pointer(&self) -> Option<NonNull<c_void>> {
        (!self.name.starts_with("player")).then(NonNull::dangling)
    }
    fn apply_props(&self, mask: u64, from: &mut WireReader, live: &LiveInlays) -> Option<()> {
        if mask & 1 != 0 {
            self.say(format!("label={}", SharedString::read_from(from)?));
        }
        if mask & 2 != 0 {
            self.say(format!("on={}", bool::read_from(from)?));
        }
        if mask & 4 != 0 {
            let player = Option::<u32>::read_from(from)?;
            let player = player.map(|id| live.get::<Fake>(id).unwrap().name.clone());
            self.say(format!("player={player:?}"));
        }
        Some(())
    }
    fn run_command(&self, index: u16, from: &mut WireReader, _: &LiveInlays) -> Option<()> {
        self.say(format!("command {index}: {}", i32::read_from(from)?));
        Some(())
    }
    fn screen_proximity_changed(&self, proximity: ScreenProximity) {
        self.say(format!("{proximity:?}"));
    }
    fn reset_for_next_inlay(&self) {
        self.say("reset");
    }
    fn before_view_removed(&self) {
        self.say("leaves");
    }
    fn handle_input(&self, input: &PlatformInput) -> bool {
        let heard = match input {
            PlatformInput::MouseDown(event) => format!("down {}", event.position),
            PlatformInput::MouseUp(event) => format!("up {}", event.position),
            PlatformInput::MouseExited(event) => {
                self.world
                    .exit(format!("{} exited {}", self.name, event.position));
                return self.uses_input;
            }
            PlatformInput::Scroll(event) => format!("scroll {}", event.position),
            PlatformInput::Pinch(event) => format!("pinch {}", event.position),
            _ => return false,
        };
        self.say(heard);
        self.uses_input
    }
}

/// A view kind's spec, and how it is made.
macro_rules! view_spec {
    ($name:literal, $input:expr, $policy:expr) => {
        InlayViewSpec::new(
            InlayKindSpec::new($name).rust_constructor(Some(|sender, _, cx| {
                make($name, sender, cx).map(|made| made as _)
            })),
            $input,
            $policy,
        )
    };
}

const SHARED: NativeViewPointerInput = NativeViewPointerInput::SharedWithPage {
    drags_kept_by_view: DragAxes {
        horizontal: false,
        vertical: false,
    },
};
const POOLED: OffScreenPolicy = OffScreenPolicy::ReturnToPool {
    views_made_ahead: 0,
};

/// The view kinds, by the index `View` takes.
pub const CONTROL: usize = 0;
pub const WARMED: usize = 1;
pub const PAGE: usize = 2;
pub const VIDEO: usize = 3;
pub const USES_INPUT: usize = 4;
const VIEWS: [InlayViewSpec; 5] = [
    view_spec!("control", SHARED, POOLED),
    view_spec!(
        "warmed",
        SHARED,
        OffScreenPolicy::ReturnToPool {
            views_made_ahead: 2
        }
    ),
    view_spec!(
        "page",
        SHARED,
        OffScreenPolicy::KeepState { max_live_views: 2 }
    )
    .reports_first_frame(),
    view_spec!("video", SHARED, POOLED),
    view_spec!("uses", SHARED, POOLED),
];

/// The props of every fake: what the generator writes, by hand.
#[derive(Clone, PartialEq)]
pub struct Props {
    pub label: SharedString,
    pub on: bool,
    pub player: Option<NativeObject<Player>>,
}

impl Props {
    pub fn new(label: &'static str) -> Self {
        Self {
            label: label.into(),
            on: false,
            player: None,
        }
    }
    fn changed(&self, previous: &Self) -> u64 {
        u64::from(self.label != previous.label)
            | u64::from(self.on != previous.on) << 1
            | u64::from(self.player != previous.player) << 2
    }
    fn write(&self, mask: u64, out: &mut Vec<u8>) {
        if mask & 1 != 0 {
            self.label.write_to(out);
        }
        if mask & 2 != 0 {
            self.on.write_to(out);
        }
        if mask & 4 != 0 {
            self.player.write_to(out);
        }
    }
}

/// `on` as the view now has it.
pub struct Toggled(pub bool);

/// A command's one argument.
pub struct Flash(pub i32);

macro_rules! codec {
    () => {
        type Event = Toggled;
        type Command = Flash;

        fn changed_props_mask(&self, previous: &Self) -> u64 {
            self.0.changed(&previous.0)
        }
        fn write_props(&self, mask: u64, out: &mut Vec<u8>) {
            self.0.write(mask, out);
        }
        fn read_event(index: u16, from: &mut WireReader) -> Option<Toggled> {
            (index == 0).then(|| bool::read_from(from).map(Toggled))?
        }
        fn apply_event(&mut self, event: &Toggled) -> bool {
            self.0.on = event.0;
            true
        }
        fn write_command(command: &Flash, out: &mut Vec<u8>) -> u16 {
            command.0.write_to(out);
            7
        }
    };
}

#[derive(Clone, PartialEq)]
pub struct View<const KIND: usize>(pub Props);

impl<const KIND: usize> InlayKind for View<KIND> {
    const KIND_SPEC: InlayKindSpec = VIEWS[KIND].kind;
    codec!();
}

impl<const KIND: usize> InlayViewKind for View<KIND> {
    const VIEW_SPEC: InlayViewSpec = VIEWS[KIND];
}

#[derive(Clone, PartialEq)]
pub struct Player(pub Props);

impl InlayKind for Player {
    const KIND_SPEC: InlayKindSpec =
        InlayKindSpec::new("player").rust_constructor(Some(|sender, _, cx| {
            make("player", sender, cx).map(|made| made as _)
        }));
    codec!();
}

impl InlayObjectKind for Player {}

/// The view's `on` changed, by the view itself.
pub fn toggle(sender: &InlayEventSender, on: bool) {
    let mut bytes = Vec::new();
    on.write_to(&mut bytes);
    sender.send_event(0, bytes);
}

/// Tops of a row in each proximity; the window is 600 high and 120 around it are near.
pub const VISIBLE: f32 = 0.;
pub const NEAR: f32 = 650.;
pub const FAR: f32 = 1000.;

pub struct Row<const KIND: usize> {
    /// Its element's id, and its placeholder's selector.
    pub id: &'static str,
    pub top: f32,
    pub props: Props,
    pub sender: InlayCommandSender<View<KIND>>,
}

/// An app's page: a row per inlay, each at its `top`.
pub struct Page<const KIND: usize> {
    pub rows: Vec<Row<KIND>>,
    /// The app takes the value a view's event brings; one that does not has the old one sent back.
    pub accepts: bool,
    pub pointer_input: Option<NativeViewPointerInput>,
}

impl<const KIND: usize> Page<KIND> {
    pub fn row(&mut self, id: &str) -> &mut Row<KIND> {
        self.rows.iter_mut().find(|row| row.id == id).unwrap()
    }
}

impl<const KIND: usize> Render for Page<KIND> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pressed, scrolled) = (cx.global::<World>().clone(), cx.global::<World>().clone());
        div()
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                pressed.log("page down".into())
            })
            .on_scroll(move |_, _, _| scrolled.log("page scroll".into()))
            .children(self.rows.iter().map(|row| {
                let id = row.id;
                let inlay = Inlay::new(id, View::<KIND>(row.props.clone()))
                    .size_full()
                    .command_sender(&row.sender)
                    .placeholder(div().debug_selector(|| id.into()).size_full())
                    .on_event(cx.listener(move |page, event: &Toggled, _, cx| {
                        cx.global::<World>()
                            .log(format!("app hears {id} {}", event.0));
                        if page.accepts {
                            page.row(id).props.on = event.0;
                            cx.notify();
                        }
                    }));
                let inlay = match self.pointer_input {
                    Some(pointer_input) => inlay.pointer_input(pointer_input),
                    None => inlay,
                };
                div()
                    .absolute()
                    .top(px(row.top))
                    .w(px(50.))
                    .h(px(20.))
                    .child(inlay)
            }))
    }
}

/// A window with a page of `rows`, each (id, top), drawn once.
pub fn open<'a, const KIND: usize>(
    rows: &[(&'static str, f32)],
    cx: &'a mut TestAppContext,
) -> (Entity<Page<KIND>>, World, &'a mut VisualTestContext) {
    let world = World::default();
    cx.set_global(world.clone());
    let rows = rows
        .iter()
        .map(|&(id, top)| Row {
            id,
            top,
            props: Props::new(id),
            sender: InlayCommandSender::default(),
        })
        .collect();
    let window = cx.open_window(size(px(800.), px(600.)), |_, _| Page {
        rows,
        accepts: true,
        pointer_input: None,
    });
    let page = window.root(cx).unwrap();
    // As on Windows and Wayland, whose kinds are Rust too.
    cx.test_window(window.into())
        .set_native_view_input_support(NativeViewInputSupport::ForwardedByApp);
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    (page, world, cx)
}
