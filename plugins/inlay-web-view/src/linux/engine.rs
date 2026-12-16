//! WPE WebKit, whose objects live on one thread of this process, in its own GLib main context: everything reaches them
//! as an [`Order`], in order. No borrow of the engine and no lock is held across a call into WebKit, which may answer
//! before it returns.
//!
//! Ported from expo/exact host/linux/web/src/engine.rs @ dab971559dfb6d46160f9fb068a512146c95b8cc. Copyright (c) 2026
//! 650 Industries, Inc. (Expo). MIT, see third_party/exact/LICENSE. What a page's events mean follows tauri-apps/wry
//! src/webkitgtk @ eb9c719f957bb43c5d5507647ee56ebde6d76801.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::os::fd::BorrowedFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;

use parallax::gpui::{App, ClipboardItem, Edges, SharedString, Size, size};
use parallax_inlay::linux::{Alpha, Dmabuf, DmabufFormat, Frames, Gpu, Plane};
use parallax_inlay::{InlayEventSender, ScrollableEdges};

use super::Wake;
use super::api::{self, Api, GError, Ptr, WebKitColor, c, text};
use super::platform;
use crate::session::{self, PAGE, SETTINGS};
use crate::{
    JavascriptResult, JavascriptToEvaluate, WebPageState, WebSessionCommand, WebSessionEvent,
    WebSessionProps,
};

/// `window.parallax.postMessage(text)`, as wry adds `window.ipc`.
const BRIDGE: &str = "Object.defineProperty(window, 'parallax', { value: Object.freeze({ postMessage: s => window.webkit.messageHandlers.parallax.postMessage(s) }) });";

/// What the engine's thread does next.
pub enum Order {
    Page(u32, Ask),
    /// Nothing reads a page's picture any more: its `WPEBuffer` goes back.
    Free(u32, usize),
    /// What the person copied elsewhere, before a page pastes.
    Clipboard(String),
    Quit,
}

/// What a page is asked, by its session or the view that shows it.
pub enum Ask {
    /// Where it can scroll is told from here too.
    Open(InlayEventSender, Box<WebSessionProps>, ScrollableEdges),
    /// The changed props' bits, and all of them.
    Props(u64, Box<WebSessionProps>),
    Command(WebSessionCommand),
    /// The session's `evaluate`, and who hears its answer when there is no page to give one.
    Evaluate(InlayEventSender, JavascriptToEvaluate),
    /// This view shows it from here on, whichever did before.
    Show(Screen, Look),
    /// The view that shows it has another look.
    Look(Screen, Look),
    Leave(Screen),
    Focus(bool),
    Input(Input),
    /// The input method's text so far, with its caret in UTF-16 units; empty when it ends.
    Compose(String, u32),
    /// Text the input method has finished.
    Commit(String),
    /// The compositor is ready for another picture.
    Next,
    /// The compositor can't show the GPU's own pictures after all.
    Refused,
    Close,
}

/// A view, to the page it shows.
#[derive(Clone)]
pub struct Screen {
    pub frames: Frames,
    pub event_sender: InlayEventSender,
    pub wake: async_channel::Sender<Wake>,
}

/// How a view shows its page.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    /// Logical pixels.
    pub size: Size<i32>,
    pub scale: f32,
    pub visible: bool,
    pub transparent: bool,
    pub insets: Edges<f64>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            size: size(1, 1),
            scale: 1.,
            visible: false,
            transparent: false,
            insets: Edges::default(),
        }
    }
}

/// The person's input, positions in logical pixels from the page's top left, `held` as `WPEModifiers`.
pub enum Input {
    Button {
        /// `WPEEventType`.
        kind: u32,
        button: u32,
        /// 0 for a release.
        clicks: u32,
        at: [f64; 2],
        held: u32,
    },
    /// A move, or the pointer leaving.
    Pointer { kind: u32, at: [f64; 2], held: u32 },
    Scroll {
        by: [f64; 2],
        unit: Unit,
        at: [f64; 2],
        held: u32,
    },
    Key {
        kind: u32,
        keycode: u32,
        keysym: u32,
        held: u32,
    },
    /// A pinch's step: the page grows by this factor.
    Magnify(f64),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Unit {
    Lines,
    Pixels,
}

/// What the app's thread and the engine's share. A static, since WebKit is one per process and its thread outlives any
/// one session.
static LINE: Mutex<Line> = Mutex::new(Line::New);

enum Line {
    /// No session has been made.
    New,
    /// Opening WebKit takes a moment: orders wait.
    Starting(Vec<Order>),
    /// The engine's `GMainContext`, and what it has yet to take.
    Running(usize, Vec<Order>),
    /// WebKit can't run here, for this reason, or the app quits.
    Off(String),
}

fn line() -> MutexGuard<'static, Line> {
    // Plain values: what a panic left is still whole.
    LINE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A static, since WebKit calls back with a page's number alone, from this file's `extern "C"` functions, and [`wake`] runs
/// on any thread. Set once and never closed: GLib's types can't be unloaded.
static API: OnceLock<Api> = OnceLock::new();

/// The opened library.
#[expect(
    clippy::expect_used,
    reason = "only the engine's thread calls it, after it opened the library"
)]
pub fn api() -> &'static Api {
    API.get().expect("the engine opened WPE WebKit")
}

/// Starts the engine, the first time. A failure reaches the sessions and views as they come.
pub fn start(gpu: Option<Gpu>, cx: &mut App) {
    {
        let mut line = line();
        if !matches!(*line, Line::New) {
            return;
        }
        *line = Line::Starting(Vec::new());
    }
    let (copied, copies) = async_channel::unbounded();
    cx.spawn(async move |cx| {
        while let Ok(text) = copies.recv().await {
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
        }
    })
    .detach();
    let spawned = std::thread::Builder::new()
        .name("parallax-web".into())
        .spawn(move || run(gpu, copied));
    let mut thread = match spawned {
        Ok(thread) => Some(thread),
        Err(error) => return off(format!("its thread did not start: {error}")),
    };
    cx.on_app_quit(move |_| {
        send(Order::Quit);
        if let Some(Err(_)) = thread.take().map(std::thread::JoinHandle::join) {
            log::error!("inlay-web-view: the engine's thread panicked");
        }
        async {}
    })
    .detach();
}

/// From any thread.
pub fn send(order: Order) {
    let why = match &mut *line() {
        Line::New => return,
        Line::Starting(waiting) => return waiting.push(order),
        Line::Running(context, waiting) => {
            waiting.push(order);
            return wake(*context);
        }
        Line::Off(why) => why.clone(),
    };
    refuse(order, &why);
}

pub fn ask(page: u32, ask: Ask) {
    send(Order::Page(page, ask));
}

/// An order WebKit isn't there for.
fn refuse(order: Order, why: &str) {
    let said = SharedString::from(why.to_owned());
    match order {
        Order::Page(_, Ask::Open(event_sender, ..)) => {
            WebSessionEvent::LoadingFailed(said).send_to_app(&event_sender)
        }
        Order::Page(_, Ask::Show(screen, _)) => screen.event_sender.view_failed(said),
        Order::Page(_, Ask::Evaluate(event_sender, JavascriptToEvaluate { id, .. })) => {
            let (value, ok) = (said, false);
            WebSessionEvent::JavascriptEvaluated(JavascriptResult {
                id,
                json_or_error_message: value,
                succeeded: ok,
            })
            .send_to_app(&event_sender);
        }
        Order::Page(_, _) | Order::Free(..) | Order::Clipboard(_) | Order::Quit => {}
    }
}

fn off(why: String) {
    log::error!("inlay-web-view: {why}");
    let past = std::mem::replace(&mut *line(), Line::Off(why.clone()));
    if let Line::Starting(waiting) | Line::Running(_, waiting) = past {
        for order in waiting {
            refuse(order, &why);
        }
    }
}

/// Has the engine's loop call [`drain`]: in its next turn, also when asked from inside a call of WebKit's.
fn wake(context: usize) {
    let api = api();
    // SAFETY: a new source, given to the engine's context, which lives as long as the process; GLib takes one from any
    // thread.
    unsafe {
        let source = (api.g_idle_source_new)();
        (api.g_source_set_priority)(source, api::G_PRIORITY_DEFAULT);
        (api.g_source_set_callback)(source, drain, std::ptr::null_mut(), None);
        (api.g_source_attach)(source, context as Ptr);
        (api.g_source_unref)(source);
    }
}

unsafe extern "C" fn drain(_: Ptr) -> c_int {
    let orders = match &mut *line() {
        Line::Running(_, waiting) => std::mem::take(waiting),
        Line::New | Line::Starting(_) | Line::Off(_) => return 0,
    };
    for order in orders {
        match order {
            Order::Page(id, ask) => answer(id, ask),
            Order::Free(id, buffer) => free(id, buffer as Ptr),
            Order::Clipboard(text) => pasting(&text),
            Order::Quit => quit(),
        }
    }
    0
}

/// The engine, on its thread. Thread-local because WebKit calls back with no more than a page's number.
struct Engine {
    display: Ptr,
    context: Ptr,
    main: Ptr,
    /// Where pages that aren't private keep their cookies and storage; made for the first.
    session: Option<Ptr>,
    pages: BTreeMap<u32, Page>,
    started: Instant,
    /// The clipboard as a page or the app last left it.
    clipboard: String,
    /// [`pasting`] is setting the pages' clipboard: not a page's copy.
    putting: bool,
    copied: async_channel::Sender<String>,
}

thread_local! {
    static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
}

fn engine<T>(read: impl FnOnce(&mut Engine) -> T) -> Option<T> {
    ENGINE.with(|engine| engine.borrow_mut().as_mut().map(read))
}

fn page<T>(id: u32, read: impl FnOnce(&mut Page) -> T) -> Option<T> {
    engine(|engine| engine.pages.get_mut(&id).map(read)).flatten()
}

struct Page {
    web: Ptr,
    view: Ptr,
    toplevel: Ptr,
    event_sender: InlayEventSender,
    scrollable: ScrollableEdges,
    props: WebSessionProps,
    load: Load,
    content: Content,
    /// What the session was last told.
    state: WebPageState,
    /// The views that show it, and how. The last one has the page; the one before gets it back.
    screens: Vec<(Screen, Look)>,
    /// The page's now.
    look: Look,
    route: Route,
    /// The last picture, for a view that comes later.
    latest: Option<Arc<Lent>>,
    /// WebKit draws the next picture once it hears that this one was shown.
    unshown: Option<Arc<Lent>>,
    /// The `WPEInputMethodContext` of the page's field that has the keyboard, or null.
    field: Ptr,
    caret: [i32; 4],
    /// The input method's text so far, its caret in UTF-16 units.
    composed: (String, u32),
}

impl Page {
    fn screen(&self) -> Option<Screen> {
        self.screens.last().map(|(screen, _)| screen.clone())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Load {
    Going,
    /// Once more, because the page's process ended: if it ends again there is no third.
    Again,
    Done,
}

enum Content {
    /// No page has come yet: what WebKit draws is blank, and scripts wait.
    Blank(Vec<JavascriptToEvaluate>),
    Page,
}

/// How a picture reaches the compositor.
#[derive(Clone, Copy, PartialEq)]
enum Route {
    /// As the GPU drew it, where it did.
    Direct,
    Pixels,
}

/// A `WPEBuffer` in use. Dropped, by whichever thread, it goes back to WebKit.
struct Lent {
    page: u32,
    buffer: usize,
}

impl Drop for Lent {
    fn drop(&mut self) {
        send(Order::Free(self.page, self.buffer));
    }
}

fn run(gpu: Option<Gpu>, copied: async_channel::Sender<String>) {
    let (context, main) = match open(gpu, copied) {
        Ok(opened) => opened,
        Err(why) => return off(why),
    };
    {
        let mut line = line();
        let waiting = match &mut *line {
            Line::Starting(waiting) => std::mem::take(waiting),
            Line::New | Line::Running(..) | Line::Off(_) => Vec::new(),
        };
        *line = Line::Running(context as usize, waiting);
    }
    wake(context as usize);
    // SAFETY: this thread's own loop.
    unsafe { (api().g_main_loop_run)(main) };
}

/// Opens WPE WebKit and makes what every page shares. Gives the engine's context, pushed as this thread's, and its loop.
fn open(gpu: Option<Gpu>, copied: async_channel::Sender<String>) -> Result<(Ptr, Ptr), String> {
    let opened = Api::open()
        .map_err(|missing| format!("WPE WebKit 2.54 or later is not installed: {missing}"))?;
    sandbox()?;
    let api = API.get_or_init(|| opened);
    // SAFETY: the library's own functions, called on the thread that will own every object they make.
    unsafe {
        let version = (
            (api.webkit_get_major_version)(),
            (api.webkit_get_minor_version)(),
        );
        if version < api::OLDEST {
            let (major, minor) = version;
            return Err(format!("WPE WebKit {major}.{minor} is older than 2.54"));
        }
        let context = (api.g_main_context_new)();
        (api.g_main_context_push_thread_default)(context);
        let display = platform::display(api, gpu)
            .map_err(|why| format!("WPE WebKit is not the one this app knows: {why}"))?;
        connect(
            (api.wpe_display_get_clipboard)(display),
            c"notify::change-count",
            copied_text as *const c_void,
            0,
        );
        let web_context = (api.webkit_web_context_new)();
        let main = (api.g_main_loop_new)(context, 0);
        ENGINE.with(|engine| {
            *engine.borrow_mut() = Some(Engine {
                display,
                context: web_context,
                main,
                session: None,
                pages: BTreeMap::new(),
                started: Instant::now(),
                clipboard: String::new(),
                putting: false,
                copied,
            });
        });
        Ok((context, main))
    }
}

/// Whether WebKit's sandbox can start its processes here, asked of bubblewrap as WebKit runs it: WebKit aborts the
/// process when a child it launches cannot connect back, so a sandbox that cannot start is found before WebKit tries. A
/// person who turned WebKit's sandbox off for themselves (`WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS`) is not asked.
fn sandbox() -> Result<(), String> {
    // Inside Flatpak or Snap WebKit starts its processes through the sandbox it is in, not bubblewrap.
    let contained =
        std::path::Path::new("/.flatpak-info").exists() || std::env::var_os("SNAP").is_some();
    if contained || std::env::var_os("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS").is_some() {
        return Ok(());
    }
    // `/usr/bin/bwrap`, where distributions build WebKit to find it, else the first on the path.
    let path = std::env::var_os("PATH").unwrap_or_default();
    let bwrap = std::iter::once(PathBuf::from("/usr/bin"))
        .chain(std::env::split_paths(&path))
        .map(|folder| folder.join("bwrap"))
        .find(|candidate| candidate.is_file())
        .ok_or("WebKit's sandbox, bubblewrap (bwrap), is not installed")?;
    let probe = std::process::Command::new(&bwrap)
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--ro-bind",
            "/",
            "/",
            "true",
        ])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|error| {
            format!(
                "WebKit's sandbox, {}, did not run: {error}",
                bwrap.display()
            )
        })?;
    if probe.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&probe.stderr);
    let said = said.lines().next().unwrap_or_default().trim();
    Err(format!(
        "WebKit's sandbox cannot start its processes here: {said}"
    ))
}

/// Connects `handler` to `signal` of `instance`, with a page's number as its data.
///
/// # Safety
/// `handler` has the signal's signature.
unsafe fn connect(instance: Ptr, signal: &CStr, handler: *const c_void, id: u32) {
    // SAFETY: the caller's.
    unsafe {
        (api().g_signal_connect_data)(
            instance,
            signal.as_ptr(),
            handler,
            id as usize as Ptr,
            std::ptr::null_mut(),
            0,
        )
    };
}

fn answer(id: u32, ask: Ask) {
    if let Ask::Open(event_sender, props, scrollable) = ask {
        return open_page(id, event_sender, *props, scrollable);
    }
    let Some((web, view)) = page(id, |page| (page.web, page.view)) else {
        if matches!(ask, Ask::Evaluate(..)) {
            refuse(Order::Page(id, ask), "there is no page");
        }
        return;
    };
    let api = api();
    match ask {
        // Above.
        Ask::Open(..) => {}
        Ask::Props(mask, props) => {
            page(id, |page| page.props = *props);
            if mask & SETTINGS != 0 {
                set(id);
            }
            if mask & WebSessionProps::SCRIPTS_RUN_BEFORE_PAGE != 0 {
                add_scripts(id);
            }
            if mask & PAGE != 0 {
                load(id);
            }
        }
        Ask::Command(command) => run_command(id, web, command),
        Ask::Evaluate(_, script) => {
            run_command(id, web, WebSessionCommand::EvaluateJavascript(script))
        }
        Ask::Show(screen, look) => {
            // Re-showing a registered screen takes the page back, as on Windows: forget its
            // old place, put it last (the shown one) and hand over — never a no-op.
            page(id, |page| {
                page.screens
                    .retain(|(there, _)| there.frames != screen.frames);
                page.screens.push((screen, look));
            });
            hand_over(id);
        }
        Ask::Look(screen, look) => {
            page(id, |page| {
                for (there, past) in &mut page.screens {
                    if there.frames == screen.frames {
                        *past = look;
                    }
                }
            });
            if shows(id, &screen) {
                dress(id, look);
            }
        }
        Ask::Leave(screen) => {
            let had = shows(id, &screen);
            page(id, |page| {
                page.screens
                    .retain(|(there, _)| there.frames != screen.frames)
            });
            if had {
                hand_over(id);
                // The picture it did not show any more.
                next(id, view);
            }
        }
        // SAFETY: the page's own view.
        Ask::Focus(true) => unsafe { (api.wpe_view_focus_in)(view) },
        // SAFETY: as above.
        Ask::Focus(false) => unsafe { (api.wpe_view_focus_out)(view) },
        Ask::Input(input) => deliver(web, view, &input),
        Ask::Compose(text, caret) => compose(id, text, caret),
        Ask::Commit(text) => {
            compose(id, String::new(), 0);
            let field = page(id, |page| page.field).unwrap_or(std::ptr::null_mut());
            if !field.is_null() && !text.is_empty() {
                let text = c(&text);
                // SAFETY: the live context of the field, whose signal takes one string.
                unsafe { (api.g_signal_emit_by_name)(field, c"committed".as_ptr(), text.as_ptr()) };
            }
        }
        Ask::Next => next(id, view),
        Ask::Refused => {
            let again = page(id, |page| {
                let past = std::mem::replace(&mut page.route, Route::Pixels);
                (past == Route::Direct)
                    .then(|| page.screen().zip(page.latest.clone()))
                    .flatten()
            });
            if let Some((screen, latest)) = again.flatten() {
                log::warn!("inlay-web-view: the compositor refused a picture; copying them");
                present(id, &screen, &latest);
            }
        }
        Ask::Close => {
            let closed = engine(|engine| engine.pages.remove(&id));
            // SAFETY: the reference this module holds, let go once.
            unsafe { (api.g_object_unref)(web) };
            drop(closed);
        }
    }
}

fn shows(id: u32, screen: &Screen) -> bool {
    page(id, |page| {
        let shown = page.screens.last();
        shown.is_some_and(|(shown, _)| shown.frames == screen.frames)
    }) == Some(true)
}

/// The last view has the page from here on; with none it is out of sight.
fn hand_over(id: u32) {
    let Some((shown, past, latest)) = page(id, |page| {
        (page.screens.last().cloned(), page.look, page.latest.clone())
    }) else {
        return;
    };
    let Some((screen, look)) = shown else {
        let visible = false;
        return dress(id, Look { visible, ..past });
    };
    dress(id, look);
    if let Some(latest) = latest {
        present(id, &screen, &latest);
    }
}

/// Where cookies, storage and caches go: the XDG folders, by the app's name.
fn kept(api: &Api) -> Ptr {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let folder = |variable: &str, usual: &str| {
        let base = std::env::var_os(variable)
            .map(PathBuf::from)
            .or_else(|| Some(home.as_ref()?.join(usual)));
        session::folder(base).map(|folder| c(&folder.join("webkit").to_string_lossy()))
    };
    let folders = folder("XDG_DATA_HOME", ".local/share").zip(folder("XDG_CACHE_HOME", ".cache"));
    // SAFETY: strings WebKit copies.
    unsafe {
        match folders {
            Some((data, cache)) => (api.webkit_network_session_new)(data.as_ptr(), cache.as_ptr()),
            None => (api.webkit_network_session_new_ephemeral)(),
        }
    }
}

fn open_page(
    id: u32,
    event_sender: InlayEventSender,
    props: WebSessionProps,
    scrollable: ScrollableEdges,
) {
    let Some((display, context, session)) =
        engine(|engine| (engine.display, engine.context, engine.session))
    else {
        return;
    };
    let api = api();
    let (private, session) = match (props.private_browsing, session) {
        // SAFETY: a new session, whose reference the page takes over below.
        (true, _) => (true, unsafe {
            (api.webkit_network_session_new_ephemeral)()
        }),
        (false, Some(session)) => (false, session),
        (false, None) => {
            let session = kept(api);
            engine(|engine| engine.session = Some(session));
            (false, session)
        }
    };
    // SAFETY: the engine's objects, on its thread; each handler has its signal's signature and takes the page's number as
    // data.
    let (web, view, toplevel) = unsafe {
        let web = (api.g_object_new)(
            (api.webkit_web_view_get_type)(),
            c"display".as_ptr(),
            display,
            c"web-context".as_ptr(),
            context,
            c"network-session".as_ptr(),
            session,
            std::ptr::null::<c_char>(),
        );
        if private {
            (api.g_object_unref)(session);
        }
        if web.is_null() {
            return WebSessionEvent::LoadingFailed("WPE WebKit made no page".into())
                .send_to_app(&event_sender);
        }
        let content = (api.webkit_web_view_get_user_content_manager)(web);
        let history = (api.webkit_web_view_get_back_forward_list)(web);
        let signals: [(Ptr, &CStr, *const c_void); 13] = [
            (
                content,
                c"script-message-received::parallax",
                heard as *const c_void,
            ),
            (
                content,
                c"script-message-received::parallaxScrollableEdges",
                scrollable_edges as *const c_void,
            ),
            (web, c"load-changed", load_changed as *const c_void),
            (web, c"load-failed", load_failed as *const c_void),
            (
                web,
                c"notify::estimated-load-progress",
                progressed as *const c_void,
            ),
            (web, c"notify::title", noticed as *const c_void),
            (web, c"notify::uri", noticed as *const c_void),
            (history, c"changed", travelled as *const c_void),
            (web, c"decide-policy", decide_policy as *const c_void),
            (web, c"create", new_window as *const c_void),
            (
                web,
                c"permission-request",
                permission_request as *const c_void,
            ),
            (web, c"web-process-terminated", terminated as *const c_void),
            (web, c"context-menu", no_menu as *const c_void),
        ];
        for (instance, signal, handler) in signals {
            connect(instance, signal, handler, id);
        }
        for channel in [c"parallax", c"parallaxScrollableEdges"] {
            (api.webkit_user_content_manager_register_script_message_handler)(
                content,
                channel.as_ptr(),
                std::ptr::null(),
            );
        }
        let view = (api.webkit_web_view_get_wpe_view)(web);
        (api.g_object_set_data)(view, c"parallax-page".as_ptr(), id as usize as Ptr);
        let toplevel = (api.wpe_view_get_toplevel)(view);
        if !toplevel.is_null() {
            (api.wpe_toplevel_state_changed)(toplevel, api::WPE_TOPLEVEL_STATE_ACTIVE);
        }
        (api.wpe_view_map)(view);
        (api.wpe_view_set_visible)(view, 0);
        (web, view, toplevel)
    };
    let opened = Page {
        web,
        view,
        toplevel,
        event_sender,
        scrollable,
        props,
        load: Load::Done,
        content: Content::Blank(Vec::new()),
        state: WebPageState::default(),
        screens: Vec::new(),
        look: Look::default(),
        route: Route::Direct,
        latest: None,
        unshown: None,
        field: std::ptr::null_mut(),
        caret: [0; 4],
        composed: Default::default(),
    };
    engine(|engine| engine.pages.insert(id, opened));
    set(id);
    add_scripts(id);
    load(id);
}

/// As wry's `set_webview_settings`.
fn set(id: u32) {
    let Some((web, props)) = page(id, |page| (page.web, page.props.clone())) else {
        return;
    };
    let api = api();
    let agent = props.user_agent.as_ref().map(|agent| c(agent));
    // SAFETY: the page's own settings; WebKit copies the string, and null is its own user agent.
    unsafe {
        let settings = (api.webkit_web_view_get_settings)(web);
        (api.webkit_settings_set_user_agent)(
            settings,
            agent
                .as_ref()
                .map_or(std::ptr::null(), |agent| agent.as_ptr()),
        );
        (api.webkit_settings_set_enable_javascript)(settings, props.javascript_enabled.into());
        (api.webkit_settings_set_enable_developer_extras)(
            settings,
            props.developer_tools_enabled.into(),
        );
    }
}

/// Replaces the scripts run in every page from its next load on.
fn add_scripts(id: u32) {
    let Some((web, scripts)) = page(id, |page| {
        (page.web, page.props.scripts_run_before_page.clone())
    }) else {
        return;
    };
    let api = api();
    // SAFETY: the page's own content manager, which keeps the scripts it is given.
    unsafe {
        let content = (api.webkit_web_view_get_user_content_manager)(web);
        (api.webkit_user_content_manager_remove_all_scripts)(content);
        let own = [BRIDGE, session::scrollable_edges_script()];
        for source in own.into_iter().chain(scripts.iter().map(AsRef::as_ref)) {
            let source = c(source);
            let script = (api.webkit_user_script_new)(
                source.as_ptr(),
                api::WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
                api::WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START,
                std::ptr::null(),
                std::ptr::null(),
            );
            (api.webkit_user_content_manager_add_script)(content, script);
            (api.webkit_user_script_unref)(script);
        }
    }
}

/// The page the props name.
fn load(id: u32) {
    let Some((web, url, html)) = page(id, |page| {
        (page.web, page.props.url.clone(), page.props.html.clone())
    }) else {
        return;
    };
    let api = api();
    // SAFETY: a live web view, and strings WebKit copies.
    unsafe {
        match html {
            Some(html) => {
                (api.webkit_web_view_load_html)(web, c(&html).as_ptr(), std::ptr::null());
            }
            None if url.is_empty() => {}
            None => (api.webkit_web_view_load_uri)(web, c(&session::address(&url)).as_ptr()),
        }
    }
}

fn run_command(id: u32, web: Ptr, command: WebSessionCommand) {
    let api = api();
    // SAFETY: a live web view, and strings WebKit copies.
    unsafe {
        match command {
            WebSessionCommand::LoadUrl(url) => {
                (api.webkit_web_view_load_uri)(web, c(&session::address(&url)).as_ptr())
            }
            WebSessionCommand::GoBack => (api.webkit_web_view_go_back)(web),
            WebSessionCommand::GoForward => (api.webkit_web_view_go_forward)(web),
            WebSessionCommand::Reload => (api.webkit_web_view_reload)(web),
            WebSessionCommand::StopLoading => (api.webkit_web_view_stop_loading)(web),
            WebSessionCommand::EvaluateJavascript(script) => {
                let now = page(id, |page| match &mut page.content {
                    Content::Blank(waiting) => {
                        waiting.push(script);
                        None
                    }
                    Content::Page => Some(script),
                });
                if let Some(JavascriptToEvaluate { id: script, source }) = now.flatten() {
                    let asked = Box::into_raw(Box::new((id, script)));
                    evaluate(web, &source, Some(evaluated), asked.cast());
                }
            }
        }
    }
}

type Evaluated = unsafe extern "C" fn(Ptr, Ptr, Ptr);

/// # Safety
/// `web` is a live web view, and `data` what `answer` takes.
unsafe fn evaluate(web: Ptr, script: &str, answer: Option<Evaluated>, data: Ptr) {
    let script = c(script);
    // SAFETY: the caller's; WebKit copies the script.
    unsafe {
        (api().webkit_web_view_evaluate_javascript)(
            web,
            script.as_ptr(),
            -1,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            answer,
            data,
        )
    };
}

unsafe extern "C" fn evaluated(web: Ptr, result: Ptr, data: Ptr) {
    let api = api();
    // SAFETY: the pair `run_command` gave, taken back once; the value is this function's to let go.
    let ((page_id, id), ok, value) = unsafe {
        let asked = *Box::from_raw(data.cast::<(u32, i32)>());
        let mut error = std::ptr::null_mut();
        let value = (api.webkit_web_view_evaluate_javascript_finish)(web, result, &mut error);
        match value.is_null() {
            true => (asked, false, api.why(error)),
            false => {
                let json = api.taken((api.jsc_value_to_json)(value, 0));
                (api.g_object_unref)(value);
                // `undefined` has no JSON; the other engines say null.
                let json = match json.is_empty() {
                    true => "null".into(),
                    false => json,
                };
                (asked, true, json)
            }
        }
    };
    let value = value.into();
    tell(
        page_id,
        &WebSessionEvent::JavascriptEvaluated(JavascriptResult {
            id,
            json_or_error_message: value,
            succeeded: ok,
        }),
    );
}

/// Says something of a page to its session.
fn tell(id: u32, event: &WebSessionEvent) {
    if let Some(event_sender) = page(id, |page| page.event_sender.clone()) {
        event.send_to_app(&event_sender);
    }
}

fn tell_state(id: u32) {
    let Some((web, load)) = page(id, |page| (page.web, page.load)) else {
        return;
    };
    let api = api();
    // SAFETY: plain getters on a live web view; the strings are copied.
    let state = unsafe {
        WebPageState {
            url: text((api.webkit_web_view_get_uri)(web)).into(),
            title: text((api.webkit_web_view_get_title)(web)).into(),
            can_go_back: (api.webkit_web_view_can_go_back)(web) != 0,
            can_go_forward: (api.webkit_web_view_can_go_forward)(web) != 0,
            is_loading: load != Load::Done,
        }
    };
    // WebKit says one change in several ways.
    let news = page(id, |page| {
        let past = std::mem::replace(&mut page.state, state.clone());
        past != state
    });
    if news == Some(true) {
        tell(id, &WebSessionEvent::PageStateChanged(state));
    }
}

unsafe extern "C" fn load_changed(web: Ptr, event: u32, data: Ptr) {
    let id = data as usize as u32;
    let waiting = page(id, |page| {
        page.load = match (event, page.load) {
            (api::WEBKIT_LOAD_FINISHED, _) => Load::Done,
            (_, Load::Again) => Load::Again,
            (_, Load::Going | Load::Done) => Load::Going,
        };
        match event {
            api::WEBKIT_LOAD_COMMITTED => std::mem::replace(&mut page.content, Content::Page),
            _ => Content::Page,
        }
    });
    // A new document has none, and may have a style of its own there.
    if event == api::WEBKIT_LOAD_COMMITTED
        && page(id, |page| page.look.insets) != Some(Edges::default())
    {
        inset(id);
    }
    if let Some(Content::Blank(scripts)) = waiting {
        for script in scripts {
            run_command(id, web, WebSessionCommand::EvaluateJavascript(script));
        }
    }
    tell_state(id);
}

unsafe extern "C" fn progressed(web: Ptr, _: Ptr, data: Ptr) {
    // SAFETY: the web view whose signal this is.
    let progress = unsafe { (api().webkit_web_view_get_estimated_load_progress)(web) };
    tell(
        data as usize as u32,
        &WebSessionEvent::LoadingProgressChanged(progress),
    );
}

/// The title or the URL is another.
unsafe extern "C" fn noticed(_: Ptr, _: Ptr, data: Ptr) {
    tell_state(data as usize as u32);
}

/// The history is another.
unsafe extern "C" fn travelled(_: Ptr, _: Ptr, _: Ptr, data: Ptr) {
    tell_state(data as usize as u32);
}

/// WebKit then shows its own page saying why.
unsafe extern "C" fn load_failed(
    _: Ptr,
    _: u32,
    url: *const c_char,
    error: *const GError,
    data: Ptr,
) -> c_int {
    let api = api();
    // SAFETY: the signal's URL and error, alive until it returns.
    let (failure, url, why) = unsafe {
        let GError {
            domain,
            code,
            message,
        } = *error;
        ((domain, code), text(url), text(message))
    };
    // Another navigation, `stop` or a link the app took.
    // SAFETY: plain calls.
    let replaced = unsafe {
        [
            (
                (api.webkit_network_error_quark)(),
                api::WEBKIT_NETWORK_ERROR_CANCELLED,
            ),
            (
                (api.webkit_policy_error_quark)(),
                api::WEBKIT_POLICY_ERROR_FRAME_LOAD_INTERRUPTED_BY_POLICY_CHANGE,
            ),
        ]
    };
    if !replaced.contains(&failure) {
        give_up(data as usize as u32, format!("{url}: {why}").into());
    }
    0
}

/// No page comes: the scripts that waited for it hear so too.
fn give_up(id: u32, why: SharedString) {
    let waiting = page(id, |page| match &mut page.content {
        Content::Blank(waiting) => std::mem::take(waiting),
        Content::Page => Vec::new(),
    });
    tell(id, &WebSessionEvent::LoadingFailed(why.clone()));
    for JavascriptToEvaluate { id: script, .. } in waiting.unwrap_or_default() {
        let refused = JavascriptResult {
            id: script,
            json_or_error_message: why.clone(),
            succeeded: false,
        };
        tell(id, &WebSessionEvent::JavascriptEvaluated(refused));
    }
}

/// What the page sent with `window.parallax.postMessage`.
unsafe extern "C" fn heard(_: Ptr, value: Ptr, data: Ptr) {
    let api = api();
    // SAFETY: the message's value; its string is this function's to free.
    let text = unsafe { api.taken((api.jsc_value_to_string)(value)) };
    tell(
        data as usize as u32,
        &WebSessionEvent::PageMessageReceived(text.into()),
    );
}

/// Which ways the page can scroll under the pointer, from `session::scrollable_edges_script`.
unsafe extern "C" fn scrollable_edges(_: Ptr, value: Ptr, data: Ptr) {
    let api = api();
    // SAFETY: the message's value; its string is this function's to free.
    let edges = unsafe { api.taken((api.jsc_value_to_string)(value)) };
    page(data as usize as u32, |page| {
        page.scrollable.set_bits(edges.parse().unwrap_or_default());
    });
}

/// Where a `WebKitNavigationAction` goes.
///
/// # Safety
/// `action` is live.
unsafe fn target(action: Ptr) -> String {
    let api = api();
    // SAFETY: the caller's.
    unsafe {
        let request = (api.webkit_navigation_action_get_request)(action);
        text((api.webkit_uri_request_get_uri)(request))
    }
}

/// `window.open`; a link to a new window comes to [`decide_policy`] first.
unsafe extern "C" fn new_window(_: Ptr, action: Ptr, data: Ptr) -> Ptr {
    // SAFETY: the signal's action.
    let url = unsafe { target(action) };
    tell(
        data as usize as u32,
        &WebSessionEvent::LinkSentToApp(url.into()),
    );
    std::ptr::null_mut()
}

/// Links the app takes go to it, and a response WebKit cannot show is not downloaded.
unsafe extern "C" fn decide_policy(_: Ptr, decision: Ptr, kind: u32, data: Ptr) -> c_int {
    let id = data as usize as u32;
    let api = api();
    // SAFETY: the decision of the signal, of the kind it names.
    unsafe {
        let refused = match kind {
            api::WEBKIT_POLICY_DECISION_TYPE_RESPONSE => {
                let shows =
                    (api.webkit_response_policy_decision_is_mime_type_supported)(decision) != 0;
                if !shows {
                    log::warn!("inlay-web-view: a page the engine can't show was not downloaded");
                }
                !shows
            }
            api::WEBKIT_POLICY_DECISION_TYPE_NAVIGATION_ACTION
            | api::WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION => {
                let url = target((api
                    .webkit_navigation_policy_decision_get_navigation_action)(
                    decision
                ));
                let external = kind == api::WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION
                    || page(id, |page| {
                        session::external(&page.props.url_schemes_sent_to_app, &url)
                    }) == Some(true);
                if external {
                    tell(id, &WebSessionEvent::LinkSentToApp(url.into()));
                }
                external
            }
            _ => false,
        };
        if refused {
            (api.webkit_policy_decision_ignore)(decision);
        }
        refused.into()
    }
}

/// WebKit has no way to ask the person here, so a page gets no camera, position or notifications.
unsafe extern "C" fn permission_request(_: Ptr, request: Ptr, _: Ptr) -> c_int {
    // SAFETY: the request of the signal.
    unsafe { (api().webkit_permission_request_deny)(request) };
    1
}

/// WPE WebKit has no menu of its own: it waits for one only the app could show.
unsafe extern "C" fn no_menu(_: Ptr, _: Ptr, _: Ptr, _: Ptr) -> c_int {
    1
}

/// The page's process ended: the page is loaded again, once. Before its first page it never started, which no page
/// survives.
unsafe extern "C" fn terminated(web: Ptr, reason: u32, data: Ptr) {
    let id = data as usize as u32;
    let Some((load, blank, screen)) = page(id, |page| {
        let blank = matches!(page.content, Content::Blank(_));
        (page.load, blank, page.screen())
    }) else {
        return;
    };
    let why = match (load, blank) {
        (Load::Going | Load::Done, false) => {
            let own = page(id, |page| {
                (page.content, page.load) = (Content::Blank(Vec::new()), Load::Again);
                page.props.html.is_some() && page.state.url == "about:blank"
            });
            let why = "the page's process ended; it is loaded again".into();
            tell(id, &WebSessionEvent::LoadingFailed(why));
            return match own {
                // The app's `html` has no address to load again.
                Some(true) => self::load(id),
                // SAFETY: the web view whose signal this is.
                _ => unsafe { (api().webkit_web_view_reload)(web) },
            };
        }
        (Load::Again, _) => SharedString::from("the page's process ended again"),
        (Load::Going | Load::Done, true) => {
            let why = format!("the page's process did not start (reason {reason})");
            if let Some(screen) = screen {
                screen.event_sender.view_failed(why.clone());
            }
            why.into()
        }
    };
    give_up(id, why);
    page(id, |page| {
        page.load = Load::Done;
        // It had a page: the app may load another.
        if load == Load::Again {
            page.content = Content::Page;
        }
    });
    tell_state(id);
}

/// The page takes its view's look.
fn dress(id: u32, look: Look) {
    let Some((web, view, toplevel, past)) = page(id, |page| {
        let past = std::mem::replace(&mut page.look, look);
        (page.web, page.view, page.toplevel, past)
    }) else {
        return;
    };
    let api = api();
    // SAFETY: the page's own web view, view and toplevel.
    unsafe {
        if !toplevel.is_null() {
            if look.scale != past.scale {
                (api.wpe_toplevel_scale_changed)(toplevel, look.scale.into());
            }
            if look.size != past.size {
                (api.wpe_toplevel_resize)(toplevel, look.size.width, look.size.height);
            }
        }
        let color = WebKitColor {
            red: 1.,
            green: 1.,
            blue: 1.,
            alpha: if look.transparent { 0. } else { 1. },
        };
        (api.webkit_web_view_set_background_color)(web, &color);
        (api.wpe_view_set_visible)(view, look.visible.into());
    }
    if look.insets != past.insets {
        inset(id);
    }
}

fn inset(id: u32) {
    let Some((web, insets)) = page(id, |page| (page.web, page.look.insets)) else {
        return;
    };
    // SAFETY: a live web view, and nobody to answer.
    unsafe { evaluate(web, &session::inset(insets), None, std::ptr::null_mut()) };
}

/// The milliseconds since the engine started, an event's time.
fn now() -> u32 {
    engine(|engine| engine.started.elapsed().as_millis() as u32).unwrap_or(0)
}

/// Hands the person's input to WebKit.
fn deliver(web: Ptr, view: Ptr, input: &Input) {
    let (api, time) = (api(), now());
    let mouse = api::WPE_INPUT_SOURCE_MOUSE;
    // SAFETY: WPE's constructors, for a live view; the event is given and let go of once.
    unsafe {
        let event = match *input {
            Input::Button {
                kind,
                button,
                clicks,
                at: [x, y],
                held,
            } => (api.wpe_event_pointer_button_new)(
                kind, view, mouse, time, held, button, x, y, clicks,
            ),
            Input::Pointer {
                kind,
                at: [x, y],
                held,
            } => (api.wpe_event_pointer_move_new)(kind, view, mouse, time, held, x, y, 0., 0.),
            Input::Scroll {
                by: [right, down],
                unit,
                at: [x, y],
                held,
            } => {
                let precise = (unit == Unit::Pixels).into();
                (api.wpe_event_scroll_new)(view, mouse, time, held, right, down, precise, 0, x, y)
            }
            Input::Key {
                kind,
                keycode,
                keysym,
                held,
            } => {
                let keyboard = api::WPE_INPUT_SOURCE_KEYBOARD;
                (api.wpe_event_keyboard_new)(kind, view, keyboard, time, held, keycode, keysym)
            }
            Input::Magnify(by) => {
                let now = (api.webkit_web_view_get_magnification)(web);
                return (api.webkit_web_view_set_magnification)(web, (now * by).max(1.));
            }
        };
        if !event.is_null() {
            (api.wpe_view_event)(view, event);
            (api.wpe_event_unref)(event);
        }
    }
}

/// The page a view of this module's type is of.
fn page_of(view: Ptr) -> u32 {
    // SAFETY: such a view, whose data `open_page` set; null before.
    unsafe { (api().g_object_get_data)(view, c"parallax-page".as_ptr()) as usize as u32 }
}

/// WebKit drew a picture of the page.
pub fn rendered(view: Ptr, buffer: Ptr) {
    let id = page_of(view);
    // SAFETY: the buffer WebKit hands over, kept until nothing reads it ([`free`]).
    unsafe { (api().g_object_ref)(buffer) };
    let lent = Arc::new(Lent {
        page: id,
        buffer: buffer as usize,
    });
    let screen = page(id, |page| {
        page.unshown = Some(lent.clone());
        if matches!(page.content, Content::Blank(_)) {
            return None;
        }
        page.latest = Some(lent.clone());
        page.screen()
    });
    match screen.flatten() {
        Some(screen) => present(id, &screen, &lent),
        // Nobody sees it: WebKit goes on at once.
        None => next(id, view),
    }
}

/// Gives a picture to the view that shows the page.
fn present(id: u32, screen: &Screen, lent: &Arc<Lent>) {
    let (api, buffer) = (api(), lent.buffer as Ptr);
    // SAFETY: a buffer WebKit lent, alive as long as `lent`.
    let size = unsafe {
        size(
            (api.wpe_buffer_get_width)(buffer),
            (api.wpe_buffer_get_height)(buffer),
        )
    };
    // SAFETY: as above; the type is the library's own.
    let direct = unsafe {
        (api.g_type_check_instance_is_a)(buffer, (api.wpe_buffer_dma_buf_get_type)()) != 0
    };
    if direct && page(id, |page| page.route) == Some(Route::Direct) {
        // SAFETY: a `WPEBufferDMABuf`, whose descriptors stay open as long as it lives.
        let picture = unsafe {
            Dmabuf {
                size,
                format: DmabufFormat {
                    fourcc: (api.wpe_buffer_dma_buf_get_format)(buffer),
                    modifier: (api.wpe_buffer_dma_buf_get_modifier)(buffer),
                },
                planes: (0..(api.wpe_buffer_dma_buf_get_n_planes)(buffer))
                    .map(|plane| Plane {
                        fd: BorrowedFd::borrow_raw((api.wpe_buffer_dma_buf_get_fd)(buffer, plane)),
                        offset: (api.wpe_buffer_dma_buf_get_offset)(buffer, plane),
                        stride: (api.wpe_buffer_dma_buf_get_stride)(buffer, plane),
                    })
                    .collect(),
            }
        };
        return screen.frames.show(picture, Box::new(lent.clone()));
    }
    let drawn = read(buffer, size, |source, stride| {
        let row = size.width as usize * 4;
        screen.frames.draw(size, Alpha::Premultiplied, |target| {
            for (to, from) in target.chunks_exact_mut(row).zip(source.chunks(stride)) {
                to.copy_from_slice(&from[..row]);
            }
        })
    });
    if let Err(why) = drawn {
        log::error!("inlay-web-view: a picture was not shown: {why}");
    }
}

/// The pixels of a buffer, and their bytes a row: premultiplied, blue first.
fn read(
    buffer: Ptr,
    size: Size<i32>,
    take: impl FnOnce(&[u8], usize) -> Result<(), String>,
) -> Result<(), String> {
    let api = api();
    let mut error = std::ptr::null_mut();
    // SAFETY: a live buffer, which owns the bytes it gives and keeps them while it lives.
    unsafe {
        let pixels = (api.wpe_buffer_import_to_pixels)(buffer, &mut error);
        if pixels.is_null() {
            return Err(api.why(error));
        }
        let mut length = 0;
        let data = (api.g_bytes_get_data)(pixels, &mut length);
        let Size { width, height } = size;
        let stride = length.checked_div(height.max(0) as usize).unwrap_or(0);
        if data.is_null() || width <= 0 || stride < width as usize * 4 {
            return Err(format!("{width}x{height} in {length} bytes"));
        }
        take(std::slice::from_raw_parts(data, length), stride)
    }
}

/// WebKit draws its next picture.
fn next(id: u32, view: Ptr) {
    if let Some(shown) = page(id, |page| page.unshown.take()).flatten() {
        // SAFETY: the page's own view, and a buffer it gave that `shown` keeps.
        unsafe { (api().wpe_view_buffer_rendered)(view, shown.buffer as Ptr) };
    }
}

fn free(id: u32, buffer: Ptr) {
    let api = api();
    // SAFETY: a buffer the page's own view gave, and the reference `rendered` took, let go of once.
    unsafe {
        if let Some(view) = page(id, |page| page.view) {
            (api.wpe_view_buffer_released)(view, buffer);
        }
        (api.g_object_unref)(buffer);
    }
}

/// Wakes the view that shows the page.
fn wake_view(id: u32, wake: Wake) {
    if let Some(screen) = page(id, |page| page.screen()).flatten() {
        screen.wake.try_send(wake).ok();
    }
}

/// The page wants the pointer to be `name`, as CSS names it.
pub fn cursor(view: Ptr, name: &str) {
    wake_view(page_of(view), Wake::cursor(name));
}

/// A field of the page has the keyboard, through this `WPEInputMethodContext`; null when none does.
pub fn typing(view: Ptr, field: Ptr) {
    let id = page_of(view);
    let caret = page(id, |page| {
        page.field = field;
        page.composed = Default::default();
        (!field.is_null()).then_some(page.caret)
    });
    wake_view(id, Wake::Caret(caret.flatten()));
}

pub fn caret(view: Ptr, caret: [i32; 4]) {
    let id = page_of(view);
    let typing = page(id, |page| {
        page.caret = caret;
        !page.field.is_null()
    });
    if typing == Some(true) {
        wake_view(id, Wake::Caret(Some(caret)));
    }
}

/// What the input method has so far.
pub fn composing(view: Ptr) -> (String, u32) {
    page(page_of(view), |page| page.composed.clone()).unwrap_or_default()
}

/// As WPE's own Wayland input method tells WebKit.
fn compose(id: u32, text: String, caret: u32) {
    let after = !text.is_empty();
    let Some((field, past)) = page(id, |page| {
        let past = std::mem::replace(&mut page.composed, (text, caret));
        (page.field, past)
    }) else {
        return;
    };
    let before = !past.0.is_empty();
    if field.is_null() || !(before || after) {
        return;
    }
    let signals = [
        (!before).then_some(c"preedit-started"),
        Some(c"preedit-changed"),
        (!after).then_some(c"preedit-finished"),
    ];
    for signal in signals.into_iter().flatten() {
        // SAFETY: the live context of the field, whose signal takes nothing.
        unsafe { (api().g_signal_emit_by_name)(field, signal.as_ptr()) };
    }
}

/// A page, or [`pasting`], set the clipboard.
unsafe extern "C" fn copied_text(clipboard: Ptr, _: Ptr, _: Ptr) {
    let api = api();
    // SAFETY: the display's own clipboard; its content keeps the string.
    let copied = unsafe {
        let content = (api.wpe_clipboard_get_content)(clipboard);
        match content.is_null() {
            true => return,
            false => text((api.wpe_clipboard_content_get_text)(content)),
        }
    };
    engine(|engine| {
        // Also the text it copied last: another app's may have taken its place since.
        if !copied.is_empty() && !engine.putting {
            engine.copied.try_send(copied.clone()).ok();
            engine.clipboard = copied;
        }
    });
}

/// The pages' clipboard is the system's.
fn pasting(copied: &str) {
    let Some((display, past)) = engine(|engine| {
        let past = std::mem::replace(&mut engine.clipboard, copied.to_owned());
        (engine.display, past)
    }) else {
        return;
    };
    if past == copied {
        return;
    }
    let api = api();
    // SAFETY: the display's own clipboard, which keeps the content it is given; WebKit copies the string.
    unsafe {
        let content = (api.wpe_clipboard_content_new)();
        (api.wpe_clipboard_content_set_text)(content, c(copied).as_ptr());
        engine(|engine| engine.putting = true);
        (api.wpe_clipboard_set_content)((api.wpe_display_get_clipboard)(display), content);
        engine(|engine| engine.putting = false);
        (api.wpe_clipboard_content_unref)(content);
    }
}

/// The app quits: every page goes, and the loop ends with this turn.
fn quit() {
    // Dropped after the lock: what waits may hold pictures, which are sent back.
    let _past = std::mem::replace(&mut *line(), Line::Off("the app is quitting".into()));
    let Some((pages, session, main)) = engine(|engine| {
        let pages = std::mem::take(&mut engine.pages);
        (pages, engine.session.take(), engine.main)
    }) else {
        return;
    };
    let api = api();
    // SAFETY: the references this module holds, let go of once; this thread's own loop.
    unsafe {
        for page in pages.values() {
            (api.g_object_unref)(page.web);
        }
        if let Some(session) = session {
            (api.g_object_unref)(session);
        }
        (api.g_main_loop_quit)(main);
    }
}
