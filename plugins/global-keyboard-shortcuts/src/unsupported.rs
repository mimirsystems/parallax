//! Phones and browsers: a page or an app only gets the keys sent to it.

use parallax::gpui::{App, Task};

use crate::Error;

pub(crate) struct Handle;

pub(crate) fn register_task(
    _accelerator: &str,
    _description: &str,
    _cx: &App,
) -> Task<Result<(String, Handle), Error>> {
    Task::ready(Err(Error::NotAvailable))
}
