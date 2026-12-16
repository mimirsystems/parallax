//! `parallax::app`: the ten-line app. One window, the platform behaviour row, the widgets, the neutral look, a fallback
//! UI font on the web, and the app's view as the scrolling (or, with `app_fixed`, fixed) body of a Scaffold
//! (docs/facade-app.md).

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Subscription, TaskExt as _, TitlebarOptions, Window, WindowOptions,
};

use crate::{
    platform::{self, behaviour::device_behaviour},
    run_with_window_when_shown, widgets,
};

/// Target → who draws the title bar of [`app`]'s window. A Linux compositor without server-side decorations (GNOME)
/// would leave the window bare, so Linux asks for client decorations and the Scaffold draws the bar; macOS and
/// Windows keep the OS's. To change a target's chrome: its row.
const APP_CHROME: widgets::WindowChrome = cfg_select! {
    target_os = "linux" => widgets::WindowChrome::Client,
    _ => widgets::WindowChrome::Native,
};

/// The UI font [`app`] loads on the web when the app loaded none: a browser gives GPUI no system fonts. Geist Regular
/// (126 KB, SIL OFL 1.1, fonts/OFL.txt), the docs site's face.
#[cfg(target_family = "wasm")]
const WEB_FALLBACK_FONT: &[u8] = include_bytes!("../fonts/Geist-Regular.ttf");

/// How [`app`]'s Scaffold holds the app's view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppBody {
    /// The Scaffold's scrolling body ([`app`]): pages of content.
    Scrolls,
    /// A fixed body that fills the window under the app bar ([`app_fixed`]): a `NavigationShell`, a `Split`, any
    /// full-height layout that scrolls its own parts.
    Fixed,
}

/// [`app`]'s window content: the app's view as the body of a Scaffold with an app bar titled `title`.
struct AppShell<V: 'static> {
    title: SharedString,
    body: AppBody,
    view: Entity<V>,
    /// The neutral look follows the OS's light or dark setting while the window lives.
    _appearance: Subscription,
}

impl<V: Render> Render for AppShell<V> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scaffold = widgets::Scaffold::new("app")
            .window_chrome(APP_CHROME)
            .app_bar(widgets::AppBar::new("app-bar").title(self.title.clone()))
            .child(self.view.clone());
        match self.body {
            AppBody::Scrolls => scaffold,
            AppBody::Fixed => scaffold.fixed(),
        }
    }
}

/// Once per process, for [`app`] and [`android_app!`](crate::android_app): the widgets' keys and overlays, and on
/// the web a fallback UI font if the app loaded none. Public only for the macro.
#[doc(hidden)]
pub fn app_launch(cx: &mut App) {
    widgets::init(cx);
    #[cfg(target_family = "wasm")]
    if cx.text_system().all_font_names().is_empty()
        && let Err(error) = cx
            .text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(WEB_FALLBACK_FONT)])
    {
        log::error!("cannot load the fallback UI font: {error:#}");
    }
}

/// Opens [`app`]'s window: the neutral look (following the OS's light or dark setting), widgets' `Root` around a
/// Scaffold whose app bar reads `title` and whose scrolling body is the view `build` makes. Every target; on Android
/// once per Activity ([`android_app!`](crate::android_app)). Public only for the macro.
#[doc(hidden)]
pub fn open_app_window<V: Render>(
    cx: &mut App,
    title: impl Into<SharedString>,
    build: impl Fn(&mut Window, &mut Context<V>) -> V + 'static,
) {
    open_app_window_as(cx, AppBody::Scrolls, title, build);
}

/// [`open_app_window`] with the body `body`. Public only for the macros.
#[doc(hidden)]
pub fn open_app_window_as<V: Render>(
    cx: &mut App,
    body: AppBody,
    title: impl Into<SharedString>,
    build: impl Fn(&mut Window, &mut Context<V>) -> V + 'static,
) {
    // The device is probed here, once per window, where the row reaches the theme (docs/widgets-space.md).
    let behaviour = match device_behaviour() {
        Ok(behaviour) => behaviour,
        Err(error) => {
            return log::error!("no behaviour row, so no theme and no window: {error}");
        }
    };
    let title = title.into();
    let options = APP_CHROME.options(WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.clone()),
            ..Default::default()
        }),
        ..Default::default()
    });
    // Windows open asynchronously (GPUI 0.3.16, Zed 2593960): the task is detached so the request is not cancelled,
    // and a failure is logged when it lands.
    cx.open_window(options, move |window, cx| {
        let appearance = widgets::Theme::sync_system_appearance(window, cx, move |appearance| {
            widgets::Theme::neutral(appearance, &behaviour)
        });
        let view = cx.new(|cx| build(window, cx));
        let shell = cx.new(|_| AppShell {
            title,
            body,
            view,
            _appearance: appearance,
        });
        cx.new(|cx| widgets::Root::new(shell, window, cx))
    })
    .detach_and_log_err(cx);
}

/// The ten-line app: runs one window titled `title` whose content is the view `build` makes (`Hello::new`), on the
/// desktop, iOS and the web (call it from the web's `#[wasm_bindgen(start)]` after `platform::web_init()`; Android
/// starts from [`android_app!`](crate::android_app)). Applies the platform behaviour row as [`run`] does,
/// initializes the widgets, picks the neutral look (following the OS's light or dark setting), loads a small
/// fallback UI font on the web when the app loaded none, and mounts the view as the scrolling body of a
/// [`widgets::Scaffold`] with an app bar titled `title` (docs/facade-app.md).
///
/// ```ignore
/// fn main() -> Result<(), parallax::Error> {
///     parallax::app("Hello", Hello::new)
/// }
/// ```
pub fn app<V: Render>(
    title: impl Into<SharedString>,
    build: impl Fn(&mut Window, &mut Context<V>) -> V + 'static,
) -> Result<(), platform::Error> {
    app_as(AppBody::Scrolls, title.into(), build)
}

/// [`app`] with a fixed body: the view fills the window under the app bar and never scrolls as a whole. For a root
/// that is a `NavigationShell`, a `Split` or any full-height layout that scrolls its own parts; [`app`] would put it
/// in a scroll view. Android: [`android_app_fixed!`](crate::android_app_fixed).
///
/// ```ignore
/// fn main() -> Result<(), parallax::Error> {
///     parallax::app_fixed("Mail", Mail::new)
/// }
/// ```
pub fn app_fixed<V: Render>(
    title: impl Into<SharedString>,
    build: impl Fn(&mut Window, &mut Context<V>) -> V + 'static,
) -> Result<(), platform::Error> {
    app_as(AppBody::Fixed, title.into(), build)
}

fn app_as<V: Render>(
    body: AppBody,
    title: SharedString,
    build: impl Fn(&mut Window, &mut Context<V>) -> V + 'static,
) -> Result<(), platform::Error> {
    run_with_window_when_shown(app_launch, move |cx| {
        open_app_window_as(cx, body, title, build)
    })
}

/// [`app`] on Android: `parallax::android_app!("Hello", Hello::new);` once in the app's `cdylib` crate. Every
/// `ParallaxActivity` gets its own window from `build`. `title` is a literal or a `const`, `build` a function path
/// (both go into a plain function pointer). Expands to nothing off Android.
#[macro_export]
macro_rules! android_app {
    ($title:expr, $build:expr) => {
        $crate::android_main!($crate::app_launch, |cx: &mut $crate::gpui::App| {
            $crate::open_app_window(cx, $title, $build)
        });
    };
}

/// [`app_fixed`] on Android: `parallax::android_app_fixed!("Mail", Mail::new);`, as [`android_app!`](crate::android_app)
/// with a fixed body. Expands to nothing off Android.
#[macro_export]
macro_rules! android_app_fixed {
    ($title:expr, $build:expr) => {
        $crate::android_main!($crate::app_launch, |cx: &mut $crate::gpui::App| {
            $crate::open_app_window_as(cx, $crate::AppBody::Fixed, $title, $build)
        });
    };
}
