//! Phones and the web run one copy by their nature.

use futures_channel::mpsc::UnboundedSender;

use crate::{Error, OtherLaunch};

pub(crate) struct Lock;

pub(crate) fn claim(_app_id: &str, _sender: UnboundedSender<OtherLaunch>) -> Result<Lock, Error> {
    Err(Error::NotAvailable)
}
