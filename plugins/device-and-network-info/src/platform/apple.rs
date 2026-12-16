//! iPhone, iPad and Mac: `sysctl` for the machine and the OS version, `NSLocale` for the languages, the system
//! configuration framework's reachability for the route to the internet.

use std::ffi::CStr;

use objc2_foundation::NSLocale;
use system_configuration::network_reachability::{ReachabilityFlags, SCNetworkReachability};

use crate::{Connection, DeviceInfo, Error, NetworkStatus, Os};

/// The string `sysctlbyname` has for `name`.
fn sysctl_string(name: &CStr) -> Option<String> {
    let mut length = 0usize;
    // SAFETY: a null buffer asks only for the length; `name` is NUL-terminated.
    let asked = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            std::ptr::null_mut(),
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if asked != 0 || length == 0 {
        return None;
    }
    let mut buffer = vec![0u8; length];
    // SAFETY: `buffer` is `length` bytes, which the call updates to what it wrote.
    let read = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if read != 0 {
        return None;
    }
    buffer.truncate(length);
    let text = CStr::from_bytes_until_nul(&buffer).ok()?.to_str().ok()?;
    (!text.is_empty()).then(|| text.to_owned())
}

/// `hw.machine` is `iPhone15,2` on an iPhone and `arm64` on a Mac, whose model is `hw.model` (`MacBookPro18,3`).
#[cfg(target_os = "macos")]
const MODEL: &CStr = c"hw.model";
#[cfg(not(target_os = "macos"))]
const MODEL: &CStr = c"hw.machine";

#[cfg(target_os = "macos")]
const OS: Os = Os::MacOs;
#[cfg(not(target_os = "macos"))]
const OS: Os = Os::Ios;

pub(crate) fn device_info() -> Result<DeviceInfo, Error> {
    let preferred = NSLocale::preferredLanguages();
    let languages = (0..preferred.count())
        .map(|index| preferred.objectAtIndex(index).to_string())
        .collect::<Vec<_>>();
    Ok(DeviceInfo {
        os: OS,
        os_version: sysctl_string(c"kern.osproductversion"),
        manufacturer: Some("Apple".into()),
        model: sysctl_string(MODEL),
        language: languages.first().cloned().unwrap_or_else(|| "und".into()),
        languages,
    })
}

pub(crate) fn network_status() -> Result<NetworkStatus, Error> {
    // The route to a name that is never looked up: the framework answers from the routing table.
    let reachability = SCNetworkReachability::from_host(c"apple.com")
        .ok_or_else(|| Error::Failed("no reachability".into()))?;
    let flags = reachability
        .reachability()
        .map_err(|error| Error::Failed(format!("{error:?}")))?;
    let online = flags.contains(ReachabilityFlags::REACHABLE)
        && !flags.contains(ReachabilityFlags::CONNECTION_REQUIRED);
    let connection = match (online, flags.contains(ReachabilityFlags::IS_WWAN)) {
        (false, _) => Connection::Disconnected,
        (true, true) => Connection::Cellular,
        // The framework does not say Wi-Fi from Ethernet.
        (true, false) => Connection::Other,
    };
    Ok(NetworkStatus { online, connection })
}
