//! Targets without Live Activities: every call answers `Error::NotAvailable`.

use parallax::gpui::App;

use crate::{ActivityContent, ActivityId, Error, PushToken, RunningActivity};

pub fn init(_: &mut App, _: impl Fn(PushToken, &mut App) + 'static) {}

pub fn available() -> bool {
    false
}

pub fn start(_: &str, _: &str, _: &ActivityContent, _: bool) -> Result<ActivityId, Error> {
    Err(Error::NotAvailable)
}

pub fn update(_: ActivityId, _: &str, _: &ActivityContent) -> Result<(), Error> {
    Err(Error::NotAvailable)
}

pub fn end(
    _: ActivityId,
    _: Option<&str>,
    _: Option<&ActivityContent>,
    _: bool,
) -> Result<(), Error> {
    Err(Error::NotAvailable)
}

pub fn running() -> Result<Vec<RunningActivity>, Error> {
    Err(Error::NotAvailable)
}
