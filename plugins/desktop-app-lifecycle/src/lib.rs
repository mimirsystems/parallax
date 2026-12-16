//! A desktop app's life: one running copy, start at login, windows where you left them, and link schemes. Staying open
//! with no window is GPUI's default (closing the last window does not quit). Per target: README.md.

mod error;
mod link_scheme;
mod login;
mod single_instance;
mod window_memory;

pub use error::Error;
pub use window_memory::{remember_window_bounds, restored_window_bounds};

use futures_channel::mpsc::unbounded;
use futures_util::StreamExt;
use parallax::gpui::{App, Task};

use error::{check_name, check_scheme};

/// Another launch of the app: what the OS started it with, handed to the copy that was already running.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OtherLaunch {
    /// The other launch's arguments, the program's name first. A link the person opened arrives here on Windows and
    /// Linux.
    pub arguments: Vec<String>,
    /// Where the other launch started.
    pub working_directory: String,
}

/// The claim on being the only copy; dropping it lets another copy claim.
pub struct SingleInstance {
    _lock: single_instance::Lock,
    _pump: Task<()>,
}

/// Claims being the only copy of the app named `app_id` (reverse-domain, `com.example.notes`), for this person. Call it
/// first thing, before opening a window. `on_other_launch` runs on the main thread, each time the person starts another
/// copy.
///
/// In that other copy the answer is [`Error::AnotherCopyIsRunning`]: its arguments are already with this one, so it
/// should quit (`cx.quit()`). Nothing quits by itself.
pub fn claim_single_instance(
    app_id: &str,
    mut on_other_launch: impl FnMut(OtherLaunch, &mut App) + 'static,
    cx: &mut App,
) -> Task<Result<SingleInstance, Error>> {
    let claimed = check_name("the app id", app_id).and_then(|()| {
        let (sender, mut receiver) = unbounded();
        let lock = single_instance::claim(app_id, sender)?;
        let pump = cx.spawn(async move |cx| {
            while let Some(launch) = receiver.next().await {
                cx.update(|cx| on_other_launch(launch, cx));
            }
        });
        Ok(SingleInstance {
            _lock: lock,
            _pump: pump,
        })
    });
    Task::ready(claimed)
}

/// Whether the app starts when the person logs in. `app_name` is what the OS lists it as (Task Manager's Startup tab,
/// System Settings' Login Items); the program is this one. Turning it on changes the person's login items: ask first.
pub fn set_start_at_login(app_name: &str, enabled: bool, cx: &App) -> Task<Result<(), Error>> {
    let app_name = app_name.to_owned();
    cx.background_executor()
        .spawn(async move { login::set(&app_name, enabled) })
}

/// Whether [`set_start_at_login`] is on for `app_name`.
pub fn is_start_at_login(app_name: &str, cx: &App) -> Task<Result<bool, Error>> {
    let app_name = app_name.to_owned();
    cx.background_executor()
        .spawn(async move { login::is_set(&app_name) })
}

/// Makes the app the person's handler for links that begin `scheme:` (`notes://open/1`): the registry on Windows, a
/// `.desktop` file and `xdg-mime` on Linux. A Mac's schemes are `Info.plist` keys `cargo parallax` writes: answers
/// [`Error::NotAvailable`]. The link arrives as an argument of a new launch ([`OtherLaunch::arguments`]).
pub fn register_link_scheme(
    app_id: &str,
    app_name: &str,
    scheme: &str,
    cx: &App,
) -> Task<Result<(), Error>> {
    // The app name lands in a desktop file: a control character (above all a newline) would inject lines.
    let names = check_name("the app id", app_id)
        .and_then(|()| check_scheme(scheme))
        .and_then(|()| match app_name.chars().any(char::is_control) {
            true => Err(Error::BadName {
                what: "the app name",
                value: app_name.to_owned(),
            }),
            false => Ok(()),
        });
    let (app_id, app_name, scheme) = (app_id.to_owned(), app_name.to_owned(), scheme.to_owned());
    match names {
        Ok(()) => cx
            .background_executor()
            .spawn(async move { link_scheme::register(&app_id, &app_name, &scheme) }),
        Err(error) => Task::ready(Err(error)),
    }
}

/// Undoes [`register_link_scheme`]. A scheme an installer registered for the whole machine needs admin rights to go.
pub fn unregister_link_scheme(scheme: &str, cx: &App) -> Task<Result<(), Error>> {
    let scheme = scheme.to_owned();
    match check_scheme(&scheme) {
        Ok(()) => cx
            .background_executor()
            .spawn(async move { link_scheme::unregister(&scheme) }),
        Err(error) => Task::ready(Err(error)),
    }
}

/// Whether this program is the handler for `scheme`.
pub fn link_scheme_is_registered(scheme: &str, cx: &App) -> Task<Result<bool, Error>> {
    let scheme = scheme.to_owned();
    match check_scheme(&scheme) {
        Ok(()) => cx
            .background_executor()
            .spawn(async move { link_scheme::is_registered(&scheme) }),
        Err(error) => Task::ready(Err(error)),
    }
}
