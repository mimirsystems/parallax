//! Browsers: `navigator`.

use crate::{Connection, DeviceInfo, Error, NetworkStatus, Os};

pub(crate) fn device_info() -> Result<DeviceInfo, Error> {
    let navigator = web_sys::window().ok_or(Error::NotAvailable)?.navigator();
    let languages = js_sys::Array::from(&navigator.languages())
        .iter()
        .filter_map(|tag| tag.as_string())
        .collect::<Vec<_>>();
    let language = navigator
        .language()
        .or_else(|| languages.first().cloned())
        .unwrap_or_else(|| "und".into());
    Ok(DeviceInfo {
        os: Os::Web,
        os_version: None,
        manufacturer: None,
        model: None,
        language,
        languages,
    })
}

pub(crate) fn network_status() -> Result<NetworkStatus, Error> {
    let online = web_sys::window()
        .ok_or(Error::NotAvailable)?
        .navigator()
        .on_line();
    // `navigator.connection` is not in every browser, and says little: the kind is not known.
    Ok(NetworkStatus {
        online,
        connection: if online {
            Connection::Other
        } else {
            Connection::Disconnected
        },
    })
}
