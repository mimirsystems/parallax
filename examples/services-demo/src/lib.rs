//! The start of the 0.10.0 demo: one window whose buttons start, update and end a Live Activity, draw a home-screen
//! widget, and whose log shows every `AppOpened` the app receives (also on stdout).
//!
//! `launch` runs once per process, also when the OS starts the app with no window (a widget's button); `open_window`
//! runs when the app is first shown (docs/run-without-a-window.md).

use std::time::{Duration, SystemTime};

use parallax::gpui::{App, Global};
use parallax::prelude::*;
use parallax::widgets::{Section, Text};
use parallax::{AppAction, AppOpened};
use parallax_home_screen_widgets::{self as widgets, WidgetFamily, WidgetTimeline};
use parallax_live_activities::{
    self as live, ActivityContent, ActivityId, column, progress, row, symbol, text, timer,
};

actions!(services_demo, [Nudge]);

/// The activity's kind, the widget's id (`parallax.toml`'s `[[widgets]]`).
const ACTIVITY_KIND: &str = "timer";
const WIDGET_ID: &str = "demo";

/// What the window shows: one line per `AppOpened` and per call, newest last. A model, since `launch` writes to it
/// before any window exists.
#[derive(Default)]
struct Log(Vec<String>);

struct LogModel(Entity<Log>);

impl Global for LogModel {}

fn say(cx: &mut App, line: String) {
    log::info!("services-demo: {line}");
    let log = cx.global::<LogModel>().0.clone();
    log.update(cx, |log, cx| {
        log.0.push(line);
        cx.notify();
    });
}

/// The Live Activity at `done` (0 to 1), ending in a minute.
fn activity(done: f32) -> ActivityContent {
    let ends = SystemTime::now() + Duration::from_secs(60);
    let nudge = AppAction::new(Nudge).title("Nudge");
    ActivityContent {
        lock_screen: Some(
            column()
                .gap(8.0)
                .padding(16.0)
                .child(
                    row()
                        .gap(8.0)
                        .child(symbol("timer"))
                        .child(text("Services demo"))
                        .child(timer(ends, "Done")),
                )
                .child(progress(done))
                .child(text("Nudge").button(nudge)),
        ),
        compact_leading: Some(symbol("timer")),
        compact_trailing: Some(timer(ends, "")),
        minimal: Some(symbol("timer")),
        expanded_center: Some(text("Services demo")),
        expanded_bottom: Some(progress(done)),
        summary: format!("Services demo, {:.0}% done", done * 100.0),
        ..Default::default()
    }
}

struct Services {
    log: Entity<Log>,
    activity: Option<ActivityId>,
    done: f32,
    reloads: u32,
}

impl Services {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let log = cx.global::<LogModel>().0.clone();
        cx.observe(&log, |_, _, cx| cx.notify()).detach();
        Self {
            log,
            activity: None,
            done: 0.25,
            reloads: 0,
        }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        self.done = 0.25;
        let line = match live::start(ACTIVITY_KIND, &activity(self.done), false) {
            Ok(id) => {
                self.activity = Some(id);
                format!("activity started: {id:?}")
            }
            Err(error) => format!("start failed: {error}"),
        };
        say(cx, line);
    }

    fn update(&mut self, cx: &mut Context<Self>) {
        self.done = (self.done + 0.25).min(1.0);
        let line = match self
            .activity
            .map(|id| live::update(id, ACTIVITY_KIND, &activity(self.done)))
        {
            Some(Ok(())) => format!("activity updated to {:.0}%", self.done * 100.0),
            Some(Err(error)) => format!("update failed: {error}"),
            None => "no activity: start one first".into(),
        };
        say(cx, line);
    }

    fn end(&mut self, cx: &mut Context<Self>) {
        let line = match self
            .activity
            .take()
            .map(|id| live::end(id, ACTIVITY_KIND, None, true))
        {
            Some(Ok(())) => "activity ended".into(),
            Some(Err(error)) => format!("end failed: {error}"),
            None => "no activity: start one first".into(),
        };
        say(cx, line);
    }

    /// After a relaunch: adopts the first activity `running()` lists, so Update and End reach it.
    fn find_running(&mut self, cx: &mut Context<Self>) {
        let line = match live::running() {
            Ok(found) => {
                self.activity = found.first().map(|one| one.id);
                format!("running: {found:?}")
            }
            Err(error) => format!("running failed: {error}"),
        };
        say(cx, line);
    }

    fn draw_widget(&mut self, cx: &mut Context<Self>) {
        self.reloads += 1;
        let now = SystemTime::now();
        let ahead = (1..=3)
            .map(|minute| now + Duration::from_secs(60 * minute))
            .collect();
        let line = match widgets::reload(
            cx,
            WIDGET_ID,
            &WidgetTimeline {
                ahead,
                ..Default::default()
            },
        ) {
            Ok(()) => format!("widget drawn, reload {}", self.reloads),
            Err(error) => format!("widget reload failed: {error}"),
        };
        say(cx, line);
    }
}

/// One button on the demo's screen: its id, its label and what it runs.
type DemoButton = (
    &'static str,
    &'static str,
    fn(&mut Services, &mut Context<Services>),
);

impl Render for Services {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buttons: [DemoButton; 5] = [
            ("start", "Start activity", Self::start),
            ("update", "Update activity", Self::update),
            ("end", "End activity", Self::end),
            ("find", "Find running", Self::find_running),
            ("widget", "Draw widget", Self::draw_widget),
        ];
        let mut section = Section::new("Services")
            .description("A Live Activity, a home-screen widget, and every AppOpened.");
        for (id, label, run) in buttons {
            section = section.child(
                Button::new(id)
                    .label(label)
                    .on_click(cx.listener(move |this, _, _, cx| run(this, cx))),
            );
        }
        let lines = self
            .log
            .read(cx)
            .0
            .iter()
            .rev()
            .take(14)
            .cloned()
            .collect::<Vec<_>>();
        section.children(lines.into_iter().rev().map(Text::body))
    }
}

/// Sets the app up once per process: the log, what happens when the app is opened, the widget's drawing.
pub fn launch(cx: &mut App) {
    parallax::app_launch(cx);
    let log = cx.new(|_| Log::default());
    cx.set_global(LogModel(log));
    parallax::on_app_opened(cx, |opened: AppOpened, cx| {
        say(
            cx,
            format!(
                "AppOpened by {:?}, page {:?}, payload {:?}",
                opened.by, opened.page, opened.payload
            ),
        );
    });
    cx.on_action(|_: &Nudge, cx| say(cx, "Nudge action ran".into()));
    live::init(cx, |token, cx| say(cx, format!("push token: {token:?}")));
    widgets::init(cx);
    // Drawings written ahead: the counter at each of the next three minutes (a timer would tick by itself).
    widgets::register_widget(cx, WIDGET_ID, |family, at, _| {
        let minutes = at
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() / 60 % 60);
        match family {
            WidgetFamily::SystemSmall | WidgetFamily::SystemMedium => Some(
                column()
                    .gap(8.0)
                    .padding(12.0)
                    .child(text(format!("Minute {minutes}")))
                    .child(text("Nudge").button(AppAction::new(Nudge).title("Nudge"))),
            ),
            _ => None,
        }
    });
}

/// Opens the window when the app is first shown.
pub fn open_window(cx: &mut App) {
    parallax::open_app_window(cx, "Services demo", Services::new);
}

parallax::android_main!(launch, open_window);
