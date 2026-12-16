//! A Mac's link schemes are `Info.plist` keys (`cargo parallax` writes them from `parallax.toml`); phones and the web
//! have the same, or none.

use crate::Error;

pub(crate) fn register(_app_id: &str, _app_name: &str, _scheme: &str) -> Result<(), Error> {
    Err(Error::NotAvailable)
}

pub(crate) fn unregister(_scheme: &str) -> Result<(), Error> {
    Err(Error::NotAvailable)
}

pub(crate) fn is_registered(_scheme: &str) -> Result<bool, Error> {
    Err(Error::NotAvailable)
}
