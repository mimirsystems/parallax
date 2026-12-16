//! Targets without home-screen widgets: every write answers `Error::NotAvailable`.

use crate::Error;

pub fn write(_: &str, _: &str) -> Result<(), Error> {
    Err(Error::NotAvailable)
}
