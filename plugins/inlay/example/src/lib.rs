//! parallax-inlay's example: six pages behind a row of buttons, `--page <name>` opening on one (the web's `?page=`,
//! Android's `page` intent extra). Each page is a module with its state and a `draw`; to add one, a module and a row
//! of `PAGES`.

mod controls;
mod glass;
mod refused;
mod rows;
mod shapes;
mod views;

use parallax::gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, WindowBounds, WindowOptions, div, px, size,
};
use parallax::platform::behaviour::device_behaviour;
use parallax::widgets::{self, ActiveTheme as _, Appearance, Button, ButtonVariant, Root, Theme};

/// A page: its `--page` name, its button's label, and how it draws.
struct Page {
    name: &'static str,
    title: &'static str,
    draw: fn(&mut Demo, &mut Window, &mut Context<Demo>) -> AnyElement,
}

/// The pages, in the order of their buttons.
const PAGES: [Page; 6] = [
    Page {
        name: "controls",
        title: "Controls",
        draw: controls::draw,
    },
    Page {
        name: "rows",
        title: "1,000 rows",
        draw: rows::draw,
    },
    Page {
        name: "glass",
        title: "Glass",
        draw: glass::draw,
    },
    Page {
        name: "shapes",
        title: "Shapes",
        draw: shapes::draw,
    },
    Page {
        name: "refused",
        title: "Refused change",
        draw: refused::draw,
    },
    Page {
        name: "views",
        title: "Glass over views",
        draw: views::draw,
    },
];

/// The window's content: the page buttons and the page shown, each page's state beside the others'.
pub struct Demo {
    page: usize,
    controls: controls::State,
    rows: rows::State,
    glass: glass::State,
    shapes: shapes::State,
    refused: refused::State,
    views: views::State,
}

impl Demo {
    fn new(page: usize) -> Self {
        Self {
            page,
            controls: controls::State::default(),
            rows: rows::State::default(),
            glass: glass::State::default(),
            shapes: shapes::State::new(),
            refused: refused::State::default(),
            views: views::State::default(),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let safe = window.insets().safe_area;
        let page = (PAGES[self.page].draw)(self, window, cx);
        let theme = cx.theme();
        let tabs = PAGES.iter().enumerate().map(|(index, page)| {
            Button::new(page.name)
                .variant(match index == self.page {
                    true => ButtonVariant::Primary,
                    false => ButtonVariant::Ghost,
                })
                .label(page.title)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.page = index;
                    cx.notify();
                }))
        });
        div()
            .size_full()
            // Below the status bar; a page reaches the bottom edge, under the home indicator.
            .pt(safe.top)
            .pl(safe.left)
            .pr(safe.right)
            .flex()
            .flex_col()
            .bg(theme.colors.background)
            .text_color(theme.colors.foreground)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .p(px(8.))
                    .children(tabs),
            )
            .child(div().relative().flex_1().min_h_0().child(page))
    }
}

/// `--page <name>`, the first row without it; an unknown name is logged and the first row opens.
fn page_named(args: &[String]) -> usize {
    let name = args
        .windows(2)
        .find_map(|pair| (pair[0] == "--page").then(|| pair[1].as_str()));
    name.map_or(0, |name| {
        PAGES
            .iter()
            .position(|page| page.name == name)
            .unwrap_or_else(|| {
                log::error!("inlay: no page `{name}`");
                0
            })
    })
}

/// The launch arguments: the command line on desktop and iOS, the page's query on the web, the Activity's extras on
/// Android.
fn launch_args() -> Vec<String> {
    #[cfg(target_family = "wasm")]
    let args = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default()
        .trim_start_matches('?')
        .split('&')
        .filter(|pair| !pair.is_empty())
        .flat_map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            [format!("--{name}"), value.to_string()]
        })
        .collect();
    #[cfg(target_os = "android")]
    let args = parallax::android::launch_args().unwrap_or_else(|error| {
        log::error!("inlay: no launch extras: {error}");
        Vec::new()
    });
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    let args = std::env::args().skip(1).collect();
    args
}

/// Setup once per process.
pub fn launch(cx: &mut App) {
    widgets::init(cx);
}

/// Opens the window, its content in the widgets' `Root` (the fallbacks' popovers draw in it).
pub fn open_window(cx: &mut App) {
    let behaviour = match device_behaviour() {
        Ok(behaviour) => behaviour,
        Err(error) => {
            log::error!("inlay: no behaviour row for this target: {error}");
            return;
        }
    };
    Theme::neutral(Appearance::Light, &behaviour).set(cx);
    let page = page_named(&launch_args());
    let bounds = Bounds::centered(None, size(px(420.), px(760.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        let demo = cx.new(|_| Demo::new(page));
        cx.new(|cx| Root::new(demo, window, cx))
    });
    // The window opens asynchronously; the detached task keeps the request alive.
    cx.spawn(async move |_| match opened.await {
        Ok(_) => log::info!("inlay: window open"),
        Err(error) => log::error!("inlay: cannot open the window: {error:#}"),
    })
    .detach();
    cx.activate(true);
}

/// Desktop and iOS entry point (main.rs). `parallax::run` applies the platform behaviour table first.
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn main() -> Result<(), parallax::platform::Error> {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,inlay_example=info"),
    )
    .init();
    parallax::run(|cx| {
        launch(cx);
        open_window(cx);
    })
}

parallax::android_main!(launch, open_window);

/// Web entry point. A browser gives GPUI no fonts: hello's Noto Sans (OFL).
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    parallax::platform::web_init();
    let started = parallax::run(|cx| {
        let font = include_bytes!("../../../../examples/hello/fonts/NotoSans-Regular.ttf");
        match cx.text_system().add_fonts(vec![font.as_slice().into()]) {
            Ok(()) => {
                launch(cx);
                open_window(cx);
            }
            Err(error) => log::error!("inlay: cannot load the embedded font: {error:#}"),
        }
    });
    if let Err(error) = started {
        log::error!("inlay: no web platform: {error}");
    }
}
