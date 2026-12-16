//! Native islands: Parallax as a view inside an app someone else wrote (docs/native-islands.md). The app crate names its
//! islands in one table, [`native_islands!`](crate::native_islands); the host app shows one by name
//! (`ParallaxNativeIsland("feed")` in SwiftUI or Compose), as many at once as it likes, each a GPUI window of one GPUI
//! app.
//!
//! The host's view says where it is and what it hears; everything is decided here, on the web islands' table
//! ([`crate::visibility_lifecycle`]): a window opens as its island nears the screen, rests while it is out of sight,
//! and past `LIVE` windows the one out of sight longest closes. An island's view is kept while its window is closed,
//! so it comes back as it was.

#![cfg_attr(
    not(any(target_os = "android", target_os = "ios")),
    allow(
        dead_code,
        reason = "only the targets with a host view (the `os` modules) run the engine"
    )
)]

use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::BTreeMap,
    rc::{Rc, Weak},
    time::Instant,
};

use gpui::{
    AnyView, AnyWindowHandle, App, AppContext as _, AsyncApp, Bounds, Context, Empty, Entity,
    IntoElement, Pixels, QuitMode, Render, Size, Subscription, Window, WindowBounds, WindowId,
    WindowOptions,
};

use crate::{
    platform::behaviour::device_behaviour,
    visibility_lifecycle::{
        ScreenProximity, ViewLifecycleAction as Action, ViewLifecycleEvent as Event,
        ViewLifecyclePhase as Phase, view_lifecycle_transition as step,
    },
    widgets,
};

#[cfg(target_os = "ios")]
#[path = "native_island/apple.rs"]
#[doc(hidden)]
pub mod os;
#[cfg(target_os = "android")]
#[path = "native_island/android.rs"]
#[doc(hidden)]
pub mod os;
#[cfg(not(any(test, target_os = "android", target_os = "ios")))]
#[path = "native_island/none.rs"]
mod os;
// Opens and closes windows as Apple's does, in any target's test binary.
#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
#[path = "native_island/tests/host_view.rs"]
mod os;
#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests;

/// The most island windows at once (the web islands' `live`). Past it the one out of sight longest closes.
const LIVE: usize = 8;

/// One island of the app's table. Made by [`native_islands!`](crate::native_islands).
#[doc(hidden)]
pub struct NativeIslandTableRow {
    pub name: &'static str,
    /// Makes the island's root view, in its first window.
    pub build: fn(NativeIsland, &mut Window, &mut App) -> AnyView,
}

/// A named message between an island and its host app. The text is JSON by convention; neither side reads it but the
/// app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeIslandMessage {
    /// What it is about: a name the two apps agree on.
    pub name: String,
    /// What it says, as text; empty for nothing.
    pub payload_json: String,
}

/// An island, as the function that builds it sees it: what the host asked for, and the way to talk to it.
#[derive(Clone)]
pub struct NativeIsland(Rc<State>);

impl NativeIsland {
    /// Its name in the table.
    pub fn name(&self) -> &'static str {
        self.0.row.name
    }

    /// What the host app passed with the name, as it passed it: JSON by convention, empty for nothing.
    pub fn arguments_json(&self) -> &str {
        &self.0.args
    }

    /// Sends the host app the message `name` with `payload_json`. The host hears it on a later turn of its main thread.
    pub fn send_message_to_host(&self, name: &str, payload_json: &str) {
        self.0.tell(Tell::Message {
            name,
            json: payload_json,
        });
    }

    /// Hears the host app's messages, from the first one it sent on: those sent before the island was built are waiting.
    /// One listener per island, the last one set.
    pub fn on_message_from_host<V: 'static>(
        &self,
        cx: &mut Context<V>,
        hear: impl Fn(&mut V, &NativeIslandMessage, &mut Context<V>) + 'static,
    ) {
        let view = cx.weak_entity();
        let listener: Listener = Rc::new(move |message, cx| {
            // An error: the view went, and its island with it.
            view.update(cx, |view, cx| hear(view, message, cx)).ok();
        });
        let before = self.0.inbox.replace(Inbox::Listening(listener.clone()));
        if let Inbox::Waiting(messages) = before {
            cx.defer(move |cx| {
                for message in &messages {
                    listener(message, cx);
                }
            });
        }
    }
}

type Listener = Rc<dyn Fn(&NativeIslandMessage, &mut App)>;

enum Inbox {
    /// No listener yet.
    Waiting(Vec<NativeIslandMessage>),
    Listening(Listener),
}

/// What Parallax tells the host's view of an island. The host acts on it on a later turn of its main thread: some come
/// from inside a GPUI update, which it must not re-enter.
#[derive(Clone, Copy, Debug)]
enum Tell<'a> {
    /// It has no window (any more): the placeholder shows.
    Waiting,
    /// Its window's view controller, to add to the host's.
    #[cfg(target_os = "ios")]
    Place(std::ptr::NonNull<std::ffi::c_void>),
    /// It is to make its window's view, for this mount.
    #[cfg(target_os = "android")]
    Mount(i32),
    /// Its window's frames run, or stop.
    #[cfg(target_os = "android")]
    Draw,
    #[cfg(target_os = "android")]
    Rest,
    /// Its first frame is on screen: the placeholder goes.
    Live,
    Failed(&'a str),
    Message {
        name: &'a str,
        json: &'a str,
    },
}

/// One island the host app shows.
struct State {
    host: Weak<Host>,
    row: &'static NativeIslandTableRow,
    args: String,
    phase: Cell<Phase>,
    sight: Cell<ScreenProximity>,
    /// Since when it is not visible; `None` while it is.
    unseen: Cell<Option<Instant>>,
    /// The host view's size, which its window opens at.
    size: Cell<Size<Pixels>>,
    /// The number of its last mount, taken as the window is asked for ([`State::is_mounted`]).
    mount: Cell<i32>,
    /// The current mount's window, from its first build until Parallax closes it.
    window: Cell<Option<AnyWindowHandle>>,
    /// Built once; a closed window leaves it here for the next.
    view: RefCell<Option<AnyView>>,
    inbox: RefCell<Inbox>,
    /// The host's view; `None` once it closed the island.
    place: RefCell<Option<os::Place>>,
}

impl State {
    /// Whether `mount` is the current one, and still wanted: a window opens over several turns, and its island may have
    /// let it go or asked for another by then.
    fn is_mounted(&self, mount: i32) -> bool {
        self.mount.get() == mount && matches!(self.phase.get(), Phase::Warming | Phase::Live)
    }

    fn tell(&self, tell: Tell) {
        if let Some(place) = &*self.place.borrow() {
            place.tell(tell);
        }
    }
}

/// The app's islands. One per process, on the main thread ([`HOST`]).
struct Host {
    rows: &'static [NativeIslandTableRow],
    launch: fn(&mut App),
    islands: RefCell<BTreeMap<i32, Rc<State>>>,
    /// The last id given out; 0 is no island.
    last: Cell<i32>,
    /// The running app, from its launch on.
    app: OnceCell<AsyncApp>,
    look: Cell<Look>,
}

/// Whose theme the islands wear.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// The app's own: its launch set one.
    App,
    /// The neutral look, following the OS's light or dark setting, as [`app`](crate::app)'s.
    Neutral,
}

thread_local! {
    /// Why a thread-local: the host app reaches Parallax through C functions and static JNI methods that carry an
    /// island's id and nothing of Rust's. Set once, by the entry point the app's table expands to.
    // Clippy flags even the `const` form here (a false positive on this toolchain).
    #[allow(clippy::missing_const_for_thread_local)]
    static HOST: OnceCell<Rc<Host>> = const { OnceCell::new() };
}

impl Host {
    /// The process's islands: `rows` and `launch` from the app's table, the first time.
    fn install(rows: &'static [NativeIslandTableRow], launch: fn(&mut App)) -> Rc<Self> {
        HOST.with(|host| {
            host.get_or_init(|| {
                Rc::new(Self {
                    rows,
                    launch,
                    islands: RefCell::default(),
                    last: Cell::new(0),
                    app: OnceCell::new(),
                    look: Cell::new(Look::Neutral),
                })
            })
            .clone()
        })
    }

    fn current() -> Option<Rc<Self>> {
        HOST.with(|host| host.get().cloned())
    }

    /// Once GPUI runs, before any window: what [`run`](crate::run) and [`app`](crate::app) set up, then the app's own.
    fn launched(self: &Rc<Self>, cx: &mut App) {
        // The host app's life is not ours to end, and an island's window closes as it scrolls away.
        cx.set_quit_mode(QuitMode::Explicit);
        crate::apply_platform_behaviour(cx);
        crate::app_launch(cx);
        (self.launch)(cx);
        if widgets::Theme::try_global(cx).is_ok() {
            self.look.set(Look::App);
        }
        self.app.set(cx.to_async()).ok();
        let host = Rc::downgrade(self);
        cx.on_window_closed(move |_, id| {
            if let Some(host) = host.upgrade() {
                host.window_closed(id);
            }
        })
        .detach();
    }

    /// The window `id` is gone. An island that still has it did not close it, the app did: its placeholder shows, and
    /// the island's next way into the screen, or near it, makes another.
    fn window_closed(&self, id: WindowId) {
        let closed = self.islands.borrow().values().find_map(|island| {
            let window = island.window.get()?;
            (window.window_id() == id).then(|| island.clone())
        });
        if let Some(island) = closed {
            self.send(&island, Event::Lost);
        }
    }

    /// Runs `f` in the app on a later turn: the host app calls from inside its own layout, scrolling and events, some
    /// of which GPUI caused and is still in. Before the launch there is nothing to run it in.
    fn later(&self, f: impl FnOnce(&mut App) + 'static) {
        if let Some(app) = self.app.get() {
            app.spawn(async move |cx| cx.update(f)).detach();
        }
    }

    /// The host shows the island `name`: its id, or `None` when the app has none of that name.
    fn add(self: &Rc<Self>, name: &str, args: String, place: os::Place) -> Option<i32> {
        let Some(row) = self.rows.iter().find(|row| row.name == name) else {
            let known: Vec<_> = self.rows.iter().map(|row| row.name).collect();
            log::error!("parallax: no island named {name:?}; the app has {known:?}");
            return None;
        };
        let id = self.last.get() + 1;
        self.last.set(id);
        let island = State {
            host: Rc::downgrade(self),
            row,
            args,
            phase: Cell::new(Phase::Asleep),
            sight: Cell::new(ScreenProximity::Far),
            unseen: Cell::new(Some(Instant::now())),
            size: Cell::default(),
            mount: Cell::new(0),
            window: Cell::new(None),
            view: RefCell::new(None),
            inbox: RefCell::new(Inbox::Waiting(Vec::new())),
            place: RefCell::new(Some(place)),
        };
        self.islands.borrow_mut().insert(id, Rc::new(island));
        Some(id)
    }

    fn island(&self, id: i32) -> Option<Rc<State>> {
        self.islands.borrow().get(&id).cloned()
    }

    /// The host moved the island `id`: its view's `bounds`, and the part of the same window that can be `seen` there.
    /// Called for every step of a scroll, so it does nothing while the sight stays what it was.
    fn moved(&self, id: i32, bounds: Bounds<Pixels>, seen: Bounds<Pixels>) {
        let Some(island) = self.island(id) else {
            return;
        };
        let sight = match bounds.is_empty() {
            true => ScreenProximity::Far,
            false => ScreenProximity::of(bounds, seen),
        };
        island.size.set(bounds.size);
        if island.sight.replace(sight) == sight {
            return;
        }
        island.unseen.set(match sight {
            ScreenProximity::Visible => None,
            ScreenProximity::Near | ScreenProximity::Far => {
                island.unseen.get().or(Some(Instant::now()))
            }
        });
        let event = match (sight, island.phase.get()) {
            (ScreenProximity::Near | ScreenProximity::Visible, _) => Some(Event::Near),
            // Scrolled away: another try when it comes back.
            (ScreenProximity::Far, Phase::Failed) => Some(Event::Far),
            // It rests; the cap closes it.
            (ScreenProximity::Far, Phase::Asleep | Phase::Warming | Phase::Live) => None,
        };
        if let Some(event) = event {
            self.send(&island, event);
        }
        os::show(self, &island);
    }

    /// The host sends the island `id` a message.
    fn message(&self, id: i32, message: NativeIslandMessage) {
        let Some(island) = self.island(id) else {
            return;
        };
        match &mut *island.inbox.borrow_mut() {
            Inbox::Waiting(_) if island.view.borrow().is_some() => log::warn!(
                "parallax: the island {:?} hears no messages; {:?} is dropped",
                island.row.name,
                message.name
            ),
            Inbox::Waiting(messages) => messages.push(message),
            Inbox::Listening(listener) => {
                let listener = listener.clone();
                self.later(move |cx| listener(&message, cx));
            }
        }
    }

    /// The host's view is gone, and the island with it.
    fn remove(&self, id: i32) {
        let Some(island) = self.islands.borrow_mut().remove(&id) else {
            return;
        };
        island.phase.set(Phase::Asleep);
        os::unmount(self, &island);
        island.place.borrow_mut().take();
        // The view and its listener hold the island.
        island.inbox.replace(Inbox::Waiting(Vec::new()));
        island.view.borrow_mut().take();
    }

    fn send(&self, island: &Rc<State>, event: Event) {
        let (phase, action) = step(island.phase.get(), event);
        island.phase.set(phase);
        match action {
            Action::None => {}
            Action::Mount => {
                self.make_room(island);
                let mount = island.mount.get().wrapping_add(1);
                island.mount.set(mount);
                os::mount(self, island, mount);
            }
            // An island has no pool: both close its window.
            Action::Release | Action::Discard => {
                os::unmount(self, island);
                island.tell(Tell::Waiting);
            }
            Action::Unveil => {
                island.tell(Tell::Live);
                os::show(self, island);
            }
        }
    }

    /// Past the cap with `opening`, the island out of sight longest goes back to its placeholder. None out of
    /// sight: over the cap.
    fn make_room(&self, opening: &Rc<State>) {
        let open: Vec<_> = self
            .islands
            .borrow()
            .values()
            .filter(|island| !Rc::ptr_eq(island, opening))
            .filter(|island| match island.phase.get() {
                Phase::Warming | Phase::Live => true,
                Phase::Asleep | Phase::Failed => false,
            })
            .cloned()
            .collect();
        if open.len() < LIVE {
            return;
        }
        match open
            .iter()
            .filter_map(|island| Some((island.unseen.get()?, island)))
            .min_by_key(|(unseen, _)| *unseen)
        {
            Some((_, oldest)) => self.send(oldest, Event::Evict),
            None => log::warn!("parallax: more than {LIVE} islands in sight at once"),
        }
    }

    /// Opens the window `mount` asked for. Its host view is placed (Android) or will be, once it has opened (Apple:
    /// [`os::opened`]).
    fn open(&self, island: &Rc<State>, mount: i32, cx: &mut App) {
        if !island.is_mounted(mount) {
            return;
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: island.size.get(),
            })),
            titlebar: None,
            // The host app's own focus stays where it is.
            focus: false,
            ..Default::default()
        };
        let opening = cx.open_window(options, {
            let (island, look) = (island.clone(), self.look.get());
            move |window, cx| fill(&island, look, mount, window, cx)
        });
        let island = island.clone();
        cx.spawn(async move |cx| {
            let opened = opening.await;
            cx.update(|cx| {
                let current = island.is_mounted(mount);
                match opened {
                    Ok(window) if current => os::opened(&island, window.into(), cx),
                    // It closed while its window opened.
                    Ok(window) => close(window.into(), cx),
                    Err(error) if current => {
                        log::error!("parallax: the island {:?}: {error:#}", island.row.name);
                        island.broke(&error.to_string());
                    }
                    Err(_) => {}
                }
            });
        })
        .detach();
    }
}

impl State {
    fn broke(self: &Rc<Self>, why: &str) {
        if let Some(host) = self.host.upgrade() {
            host.send(self, Event::Broke);
        }
        self.tell(Tell::Failed(why));
    }
}

fn close(window: AnyWindowHandle, cx: &mut App) {
    // An error: it closed already.
    window
        .update(cx, |_, window, _| window.remove_window())
        .ok();
}

/// What an island's window holds: its view, and the neutral look's hold on the OS's light or dark setting.
struct Shell {
    /// `None` in a window that is about to close: its island let it go while it opened.
    view: Option<AnyView>,
    _appearance: Option<Subscription>,
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        match &self.view {
            Some(view) => view.clone().into_any_element(),
            None => Empty.into_any_element(),
        }
    }
}

/// The window's root: the island's view, built now or kept from its last window, in the widgets' `Root`.
fn fill(
    island: &Rc<State>,
    look: Look,
    mount: i32,
    window: &mut Window,
    cx: &mut App,
) -> Entity<widgets::Root> {
    let appearance = match (look, device_behaviour()) {
        (Look::App, _) => None,
        (Look::Neutral, Ok(behaviour)) => Some(widgets::Theme::sync_system_appearance(
            window,
            cx,
            move |appearance| widgets::Theme::neutral(appearance, &behaviour),
        )),
        (Look::Neutral, Err(error)) => {
            log::error!("parallax: no behaviour row, so no theme: {error}");
            None
        }
    };
    let view = island.is_mounted(mount).then(|| {
        island.window.set(Some(window.window_handle()));
        let kept = island.view.borrow().clone();
        kept.unwrap_or_else(|| {
            let view = (island.row.build)(NativeIsland(island.clone()), window, cx);
            island.view.replace(Some(view.clone()));
            view
        })
    });
    // A frame's callbacks run as it starts: by the second, the first is on screen.
    let drawn = {
        let island = island.clone();
        move |_: &mut Window, _: &mut App| {
            if island.is_mounted(mount)
                && let Some(host) = island.host.upgrade()
            {
                host.send(&island, Event::Drawn);
            }
        }
    };
    window.on_next_frame(move |window, _| window.on_next_frame(drawn));
    let shell = cx.new(|_| Shell {
        view,
        _appearance: appearance,
    });
    cx.new(|cx| widgets::Root::new(shell, window, cx))
}

/// The app's islands, by name: what a host app shows with `ParallaxNativeIsland("feed")` (docs/native-islands.md).
/// Write it once in the app's `cdylib` crate, beside `android_main!` or `main` if the app also runs on its own.
///
/// ```text
/// parallax::native_islands!({
///     "feed" => Feed::new,
///     "player" => Player::new,
/// });
///
/// impl Feed {
///     fn new(island: NativeIsland, window: &mut Window, cx: &mut Context<Self>) -> Self { … }
/// }
/// ```
///
/// Each builder makes the island's root view; [`NativeIsland`] has the host's arguments and messages. The view is
/// kept while the island's window is closed (out of sight, past the cap), so tie nothing in it to that window. The
/// islands wear the neutral look, as [`app`](crate::app) does; for setup or a theme of the app's own, give a launch
/// function first: `parallax::native_islands!(launch, { … })`, run once before the first window. Expands to nothing
/// where no host app can hold one.
#[macro_export]
macro_rules! native_islands {
    ({ $($rows:tt)+ }) => {
        $crate::native_islands!(|_: &mut $crate::gpui::App| {}, { $($rows)+ });
    };
    ($launch:expr, { $($name:literal => $build:expr),+ $(,)? }) => {
        $crate::__native_islands_entry!($launch, &[$($crate::native_island::NativeIslandTableRow {
            name: $name,
            build: |island, window, cx| {
                use $crate::gpui::AppContext as _;
                cx.new(|cx| ($build)(island, window, cx)).into()
            },
        }),+]);
    };
}

/// The C function the host app's Swift finds the islands through (docs/native-islands.md).
#[cfg(target_os = "ios")]
#[doc(hidden)]
#[macro_export]
macro_rules! __native_islands_entry {
    ($launch:expr, $rows:expr) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn parallax_native_islands() -> *const $crate::native_island::os::Calls {
            $crate::native_island::os::calls($rows, $launch)
        }
    };
}

/// `ParallaxNativeIslandView`'s `nativeIslands`, which Java finds by this name (docs/native-islands-android.md).
#[cfg(target_os = "android")]
#[doc(hidden)]
#[macro_export]
macro_rules! __native_islands_entry {
    ($launch:expr, $rows:expr) => {
        #[unsafe(no_mangle)]
        pub extern "system" fn Java_io_github_xuckless_parallax_ParallaxNativeIslandView_nativeIslands(
            env: $crate::android::jni::JNIEnv,
            view: $crate::android::jni::objects::JClass,
        ) {
            $crate::native_island::os::bind(env, view, $rows, $launch)
        }
    };
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[doc(hidden)]
#[macro_export]
macro_rules! __native_islands_entry {
    ($launch:expr, $rows:expr) => {
        // Checked, not run: no host app holds islands on this target.
        const _: (
            fn(&mut $crate::gpui::App),
            &[$crate::native_island::NativeIslandTableRow],
        ) = ($launch, $rows);
    };
}
