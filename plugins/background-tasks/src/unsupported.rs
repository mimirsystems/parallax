//! Targets with nothing to call (Windows, Linux and the web, unless a crate says otherwise).

use parallax::gpui::Window;

use crate::{Error, bridge::Answer};

pub(crate) struct Open;

pub(crate) fn call(
    _name: &str,
    _argument: Option<&str>,
    _send: Answer,
    _window: Option<&Window>,
) -> Result<Open, Error> {
    Err(Error::NotAvailable)
}

#[allow(dead_code)]
pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    Err(Error::NotAvailable)
}
