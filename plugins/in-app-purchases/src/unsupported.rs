//! Windows, Linux and the web.

use parallax::gpui::Window;

use crate::{Answer, Error};

pub(crate) struct Open;

pub(crate) fn call(
    _name: &str,
    _argument: Option<&str>,
    _send: Answer,
    _window: &Window,
) -> Result<Open, Error> {
    Err(Error::NotAvailable)
}

pub(crate) fn watch(_window: &Window) -> Result<(), Error> {
    Err(Error::NotAvailable)
}
