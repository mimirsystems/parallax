//! Phones and the web have no tray.

use parallax::gpui::App;

use crate::{Error, TrayConfig, TrayEvent};

/// Never made here.
pub struct Tray(());

impl Tray {
    pub(crate) fn show(
        _config: TrayConfig,
        _on_event: impl FnMut(TrayEvent, &mut App) + 'static,
        _cx: &mut App,
    ) -> Result<Self, Error> {
        Err(Error::NotAvailable)
    }

    /// Changes the icon.
    pub fn set_image(&self, _image: &crate::TrayImage) -> Result<(), Error> {
        Err(Error::NotAvailable)
    }

    /// Changes the hover text.
    pub fn set_tooltip(&self, _tooltip: Option<&str>) -> Result<(), Error> {
        Err(Error::NotAvailable)
    }

    /// Changes the menu.
    pub fn set_menu(&self, _menu: &[crate::TrayMenuItem]) -> Result<(), Error> {
        Err(Error::NotAvailable)
    }
}
