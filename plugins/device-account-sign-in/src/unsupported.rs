//! Windows, Linux and the web.

use parallax::gpui::Window;

use crate::{Account, Answer, Error, Request};

/// Nothing stays open here.
pub(crate) struct Open;

pub(crate) fn sign_in(
    _request: &Request,
    _send: Answer<Account>,
    _window: &Window,
) -> Result<Open, Error> {
    Err(Error::NotAvailable)
}

pub(crate) fn sign_out(_send: Answer<()>, _window: &Window) -> Result<Open, Error> {
    Err(Error::NotAvailable)
}
