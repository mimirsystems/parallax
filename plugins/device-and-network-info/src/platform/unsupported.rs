//! A target this crate knows nothing about.

use crate::{DeviceInfo, Error, NetworkStatus};

pub(crate) fn device_info() -> Result<DeviceInfo, Error> {
    Err(Error::NotAvailable)
}

pub(crate) fn network_status() -> Result<NetworkStatus, Error> {
    Err(Error::NotAvailable)
}
