//! Windows: the registry for the machine and the build, `GetUserDefaultLocaleName` for the language, WinRT's
//! `NetworkInformation` for the connection.

use windows::Networking::Connectivity::{
    ConnectionProfile, NetworkConnectivityLevel, NetworkInformation,
};
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows_registry::LOCAL_MACHINE;

use crate::{Connection, DeviceInfo, Error, NetworkStatus, Os};

/// `LOCALE_NAME_MAX_LENGTH`.
const LOCALE_NAME_LENGTH: usize = 85;
/// `IANA ifType` of an Ethernet adapter.
const IF_TYPE_ETHERNET: u32 = 6;

fn bios(name: &str) -> Option<String> {
    let value = LOCAL_MACHINE
        .open(r"HARDWARE\DESCRIPTION\System\BIOS")
        .ok()?
        .get_string(name)
        .ok()?;
    (!value.trim().is_empty()).then(|| value.trim().to_owned())
}

/// `10.0.<build>`: Windows 10 and 11 both say 10.0 and tell apart by the build (22000 and up is 11).
fn os_version() -> Option<String> {
    let key = LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;
    let major = key.get_u32("CurrentMajorVersionNumber").unwrap_or(10);
    let minor = key.get_u32("CurrentMinorVersionNumber").unwrap_or(0);
    let build = key.get_string("CurrentBuildNumber").ok()?;
    Some(format!("{major}.{minor}.{build}"))
}

fn language() -> Option<String> {
    let mut name = [0u16; LOCALE_NAME_LENGTH];
    // SAFETY: the buffer is `LOCALE_NAME_MAX_LENGTH` wide, as the call requires.
    let length = unsafe { GetUserDefaultLocaleName(&mut name) };
    let length = usize::try_from(length).ok()?.checked_sub(1)?;
    String::from_utf16(name.get(..length)?).ok()
}

pub(crate) fn device_info() -> Result<DeviceInfo, Error> {
    let language = language();
    Ok(DeviceInfo {
        os: Os::Windows,
        os_version: os_version(),
        manufacturer: bios("SystemManufacturer"),
        model: bios("SystemProductName"),
        language: language.clone().unwrap_or_else(|| "und".into()),
        languages: language.into_iter().collect(),
    })
}

fn connection(profile: &ConnectionProfile) -> windows::core::Result<Connection> {
    Ok(match () {
        () if profile.IsWlanConnectionProfile()? => Connection::Wifi,
        () if profile.IsWwanConnectionProfile()? => Connection::Cellular,
        () if profile.NetworkAdapter()?.IanaInterfaceType()? == IF_TYPE_ETHERNET => {
            Connection::Ethernet
        }
        () => Connection::Other,
    })
}

pub(crate) fn network_status() -> Result<NetworkStatus, Error> {
    // WinRT wants COM on the thread; "already started" and "started another way" are both fine.
    // SAFETY: no pointer is passed.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.ok();
    // No profile means no connection to the internet.
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return Ok(NetworkStatus {
            online: false,
            connection: Connection::Disconnected,
        });
    };
    let online = profile
        .GetNetworkConnectivityLevel()
        .map_err(Error::failed)?
        == NetworkConnectivityLevel::InternetAccess;
    Ok(NetworkStatus {
        online,
        connection: connection(&profile).map_err(Error::failed)?,
    })
}
