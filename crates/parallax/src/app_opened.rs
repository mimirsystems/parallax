//! The one way in and the one list of actions (docs/app-opened.md). Whatever opened the app (a link, a tapped
//! notification, an icon action, shared content, the tray, the voice assistant, a widget) reaches the app as one
//! [`AppOpened`], through [`on_app_opened`]. A thing the person can do from outside the window is written once, as an
//! [`AppAction`], and each crate shows it where its OS shows actions.

use std::rc::Rc;

use gpui::{Action, App, Global, SharedString};

/// What opened the app. More ways may come in any release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OpenedBy {
    /// A link: the app's scheme or one of its web domains.
    Link,
    /// A tapped notification, or one of its buttons.
    Notification,
    /// An action from a long press on the app's icon, the Dock or the taskbar.
    IconAction,
    /// Something shared to the app from another one.
    SharedContent,
    /// The tray or menu bar icon.
    Tray,
    /// Siri, Shortcuts or another voice assistant.
    VoiceAssistant,
    /// A home screen widget, a Control Center button or a quick settings tile.
    Widget,
    /// A result in the system's search (Spotlight) for something the app put there.
    SystemSearch,
    /// A file of one of the app's own types, opened from the file manager, the Files app or another app.
    File,
}

/// The app was opened: by what, for which page, with what. Built by the crate that heard the OS
/// (`AppOpened::new(OpenedBy::Notification).page("notes/42")`) and delivered with [`deliver_app_opened`]. More fields
/// may come in any release.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct AppOpened {
    pub by: OpenedBy,
    /// The page to show, in the app's own words. A link's is the whole link as it came (`myapp://notes/42`).
    pub page: Option<String>,
    /// What came with it, in the form the delivering crate documents (a notification's data, a shared file's path).
    pub payload: Option<String>,
}

impl AppOpened {
    /// Opened by `by`, for no page in particular.
    pub fn new(by: OpenedBy) -> Self {
        Self {
            by,
            page: None,
            payload: None,
        }
    }

    /// For `page`.
    pub fn page(mut self, page: impl Into<String>) -> Self {
        self.page = Some(page.into());
        self
    }

    /// With `payload`.
    pub fn payload(mut self, payload: impl Into<String>) -> Self {
        self.payload = Some(payload.into());
        self
    }
}

/// The app's handler, shared so it runs with the route free for it to change.
type Handler = Rc<dyn Fn(AppOpened, &mut App)>;

/// Where [`AppOpened`] events go: held until the app sets its handler, since the OS may open the app before its
/// launch got that far, then to the handler. An app-scoped GPUI `Global`, made by the first event or handler.
enum AppOpenedRoute {
    Held(Vec<AppOpened>),
    Listening(Handler),
}

impl Default for AppOpenedRoute {
    fn default() -> Self {
        Self::Held(Vec::new())
    }
}

impl Global for AppOpenedRoute {}

/// Sets the app's one handler for [`AppOpened`] (a second call replaces it). Events that came before it are handed
/// to it now, in order. Call it in `launch`, which also runs when the app starts without a window.
///
/// ```ignore
/// parallax::on_app_opened(cx, |opened, cx| match opened.page.as_deref() {
///     Some(page) => show_page(page, cx),
///     None => show_home(cx),
/// });
/// ```
pub fn on_app_opened(cx: &mut App, handler: impl Fn(AppOpened, &mut App) + 'static) {
    let handler: Handler = Rc::new(handler);
    let route = cx.default_global::<AppOpenedRoute>();
    let held = match std::mem::replace(route, AppOpenedRoute::Listening(handler.clone())) {
        AppOpenedRoute::Held(held) => held,
        AppOpenedRoute::Listening(_) => Vec::new(),
    };
    for opened in held {
        handler(opened, cx);
    }
}

/// Hands `opened` to the app's handler ([`on_app_opened`]), or holds it until there is one. For crates that hear the
/// OS open the app; on the main thread, never from inside a GPUI update that the handler could re-enter.
pub fn deliver_app_opened(cx: &mut App, opened: AppOpened) {
    let handler = match cx.default_global::<AppOpenedRoute>() {
        AppOpenedRoute::Listening(handler) => handler.clone(),
        AppOpenedRoute::Held(held) => return held.push(opened),
    };
    handler(opened, cx);
}

/// Links Android's notifications and icon actions, and a home-screen widget's tap on both systems, open the app with (an
/// `ACTION_VIEW` intent is all an Activity hears of them): the prefix, what it means, and whether the page names an action to run (an icon action; a notification's buttons
/// run theirs in `parallax-notifications`). The page is what follows the prefix. Data, so another way in is one row.
const OPENED_BY_PREFIX: [(&str, OpenedBy, bool); 5] = [
    ("parallax-notification:", OpenedBy::Notification, false),
    ("parallax-icon-action:", OpenedBy::IconAction, true),
    // The page is the widget's kind; its buttons run their actions in parallax-os-surfaces.
    ("parallax-widget:", OpenedBy::Widget, false),
    // A control's tile that opens the app: the press and the open are this one intent, the page the action's name.
    ("parallax-control:", OpenedBy::Widget, true),
    // A file of one of the app's own types (`[[app.file_types]]`): the page is its path.
    ("file://", OpenedBy::File, false),
];

/// `text` with its `%XX` escapes undone (a file URL's path); bytes that are not UTF-8 become `U+FFFD`.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| {
                text.get(at + 1..at + 3)
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            })
            .flatten();
        out.push(escaped.unwrap_or(bytes[at]));
        at += if escaped.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The link an Android plugin's intent reader gives for an `AppOpened` it read from an intent
/// (`parallax-opened:<by>\n<page>\n<payload>`), and the `by` names it may use.
const OPENED_PREFIX: &str = "parallax-opened:";
const OPENED_BY_NAME: [(&str, OpenedBy); 8] = [
    ("notification", OpenedBy::Notification),
    ("icon_action", OpenedBy::IconAction),
    ("shared_content", OpenedBy::SharedContent),
    ("tray", OpenedBy::Tray),
    ("voice_assistant", OpenedBy::VoiceAssistant),
    ("widget", OpenedBy::Widget),
    ("system_search", OpenedBy::SystemSearch),
    ("file", OpenedBy::File),
];

/// What `link` says, if it is an `OPENED_PREFIX` one with a `by` we know.
fn parse_opened_link(link: &str) -> Option<AppOpened> {
    let mut lines = link.strip_prefix(OPENED_PREFIX)?.splitn(3, '\n');
    let by = lines.next()?;
    let (_, by) = OPENED_BY_NAME.iter().find(|(name, _)| *name == by)?;
    let mut opened = AppOpened::new(*by);
    opened.page = lines
        .next()
        .filter(|page| !page.is_empty())
        .map(str::to_owned);
    opened.payload = lines
        .next()
        .filter(|payload| !payload.is_empty())
        .map(str::to_owned);
    Some(opened)
}

/// Where the platform's own way in puts the page's data: a function that gives it when the app is opened by `by`.
#[derive(Default)]
struct PayloadReaders(Vec<(OpenedBy, PayloadReader)>);

/// Reads what an extension left for the app.
type PayloadReader = fn() -> Option<String>;

impl Global for PayloadReaders {}

/// For crates on Apple: what opens the app by `by` through a `<the app's scheme>://parallax-opened/<by>` link (an
/// extension that cannot hand the app its data, a share or a file) leaves the data somewhere the app can read, and
/// `reader` reads it, once: it becomes the [`AppOpened`]'s `payload`. A second reader for the same `by` replaces the first.
pub fn set_payload_reader(cx: &mut App, by: OpenedBy, reader: PayloadReader) {
    let readers = cx.default_global::<PayloadReaders>();
    readers.0.retain(|(have, _)| *have != by);
    readers.0.push((by, reader));
}

/// What `<scheme>://parallax-opened/<by>` says: opened by `by`, with what its reader finds.
fn parse_scheme_link(cx: &mut App, link: &str) -> Option<AppOpened> {
    let (_, name) = link.split_once("://parallax-opened/")?;
    let (_, by) = OPENED_BY_NAME.iter().find(|(known, _)| *known == name)?;
    let mut opened = AppOpened::new(*by);
    let reader = cx
        .default_global::<PayloadReaders>()
        .0
        .iter()
        .find(|(have, _)| have == by)
        .map(|(_, reader)| *reader);
    opened.payload = reader.and_then(|reader| reader());
    Some(opened)
}

/// Links that opened the app, from the platform (`Platform::on_open_urls`), each as an [`OpenedBy::Link`], or as the
/// [`OPENED_BY_PREFIX`] row it starts with. What [`crate::run`] and [`crate::android_main!`] hand GPUI; public only for
/// the macro.
#[doc(hidden)]
pub fn links_opened(cx: &mut App, links: Vec<String>) {
    for link in links {
        if let Some(opened) = parse_opened_link(&link).or_else(|| parse_scheme_link(cx, &link)) {
            deliver_app_opened(cx, opened);
            continue;
        }
        let row = OPENED_BY_PREFIX.iter().find_map(|(prefix, by, runs)| {
            link.strip_prefix(prefix).map(|page| (*by, page, *runs))
        });
        let Some((by, page, runs)) = row else {
            deliver_app_opened(cx, AppOpened::new(OpenedBy::Link).page(link));
            continue;
        };
        let page = if by == OpenedBy::File {
            percent_decode(page)
        } else {
            page.to_owned()
        };
        deliver_app_opened(cx, AppOpened::new(by).page(page.clone()));
        if runs && let Ok(action) = cx.build_action(&page, None) {
            cx.dispatch_action(&*action);
        }
    }
}

/// A thing the person can do from outside the window, written once: a GPUI action with the title and icon the OS
/// shows beside it. Each crate shows it where its OS shows actions (icon actions, the tray menu, notification
/// buttons, Siri); when the person picks it, the crate dispatches `action`.
///
/// ```ignore
/// let new_note = AppAction::new(NewNote).title("New note").icon("plus");
/// ```
#[non_exhaustive]
pub struct AppAction {
    /// What runs. Its name (`action.name()`) is the id crates give the OS.
    pub action: Box<dyn Action>,
    /// What the OS shows; empty until [`AppAction::title`] sets it.
    pub title: SharedString,
    /// The icon's name, as `parallax::icons::icon` takes it (`"plus"`), where the OS shows one.
    pub icon: Option<SharedString>,
}

impl AppAction {
    /// `action`, with no title or icon yet.
    pub fn new(action: impl Action) -> Self {
        Self {
            action: Box::new(action),
            title: SharedString::default(),
            icon: None,
        }
    }

    /// Shown as `title`.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Shown with the icon named `icon` (`"plus"`, the names `parallax::icons::icon` takes).
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

impl Clone for AppAction {
    fn clone(&self) -> Self {
        Self {
            action: self.action.boxed_clone(),
            title: self.title.clone(),
            icon: self.icon.clone(),
        }
    }
}

impl std::fmt::Debug for AppAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppAction")
            .field("action", &self.action.name())
            .field("title", &self.title)
            .field("icon", &self.icon)
            .finish()
    }
}
