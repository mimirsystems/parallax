//! Browsers keep nothing a page's script cannot read: no secrets.

use parallax::gpui::{App, Task};

use crate::Error;

pub(crate) fn set(_app_id: &str, _key: &str, _value: &str, _cx: &App) -> Task<Result<(), Error>> {
    Task::ready(Err(Error::NotAvailable))
}

pub(crate) fn get(_app_id: &str, _key: &str, _cx: &App) -> Task<Result<Option<String>, Error>> {
    Task::ready(Err(Error::NotAvailable))
}

pub(crate) fn remove(_app_id: &str, _key: &str, _cx: &App) -> Task<Result<(), Error>> {
    Task::ready(Err(Error::NotAvailable))
}
