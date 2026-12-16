//! Browsers.

use parallax::gpui::{App, Task, Window};

use crate::Error;

pub(crate) struct Redirect;

impl Redirect {
    pub(crate) fn prepare(_app_scheme: &str) -> Result<Self, Error> {
        Err(Error::NotAvailable)
    }

    pub(crate) fn uri(&self) -> String {
        String::new()
    }
}

pub(crate) fn open(
    _redirect: Redirect,
    _url: String,
    _ephemeral: bool,
    _window: &Window,
    _cx: &mut App,
) -> Task<Result<String, Error>> {
    Task::ready(Err(Error::NotAvailable))
}
