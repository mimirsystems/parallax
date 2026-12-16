//! Linux: sysfs for the machine and the links, `/etc/os-release` for the distribution, the locale variables for the
//! languages.

use std::path::Path;

use crate::types::bcp47_from_posix;
use crate::{Connection, DeviceInfo, Error, NetworkStatus, Os};

fn read(path: impl AsRef<Path>) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// `VERSION_ID` of `/etc/os-release` (a rolling distribution has none), else the kernel's release.
fn os_version() -> Option<String> {
    let release = std::fs::read_to_string("/etc/os-release")
        .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"));
    let id = release.ok().and_then(|text| {
        text.lines()
            .find_map(|line| line.strip_prefix("VERSION_ID="))
            .map(|value| value.trim().trim_matches('"').to_owned())
    });
    id.filter(|id| !id.is_empty())
        .or_else(|| read("/proc/sys/kernel/osrelease"))
}

/// `LANGUAGE` (a colon list), else the first of the locale variables that is set, as POSIX gives them priority.
fn languages() -> Vec<String> {
    let list = std::env::var("LANGUAGE").unwrap_or_default();
    let mut tags = list
        .split(':')
        .filter_map(bcp47_from_posix)
        .collect::<Vec<_>>();
    if tags.is_empty() {
        let first = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find_map(|value| bcp47_from_posix(&value));
        tags.extend(first);
    }
    tags
}

pub(crate) fn device_info() -> Result<DeviceInfo, Error> {
    let languages = languages();
    Ok(DeviceInfo {
        os: Os::Linux,
        os_version: os_version(),
        manufacturer: read("/sys/class/dmi/id/sys_vendor"),
        model: read("/sys/class/dmi/id/product_name"),
        language: languages.first().cloned().unwrap_or_else(|| "und".into()),
        languages,
    })
}

/// Name prefixes of the kernel's links, so that a new kind is a row (`systemd`'s predictable names).
const KINDS: [(&str, Connection); 4] = [
    ("wl", Connection::Wifi),
    ("ww", Connection::Cellular),
    ("en", Connection::Ethernet),
    ("eth", Connection::Ethernet),
];

pub(crate) fn network_status() -> Result<NetworkStatus, Error> {
    let links = std::fs::read_dir("/sys/class/net").map_err(Error::failed)?;
    let connection = links
        .flatten()
        .filter(|link| link.file_name() != "lo")
        .filter(|link| read(link.path().join("operstate")).as_deref() == Some("up"))
        .map(|link| {
            let name = link.file_name().to_string_lossy().into_owned();
            let wireless = link.path().join("wireless").exists();
            match (
                wireless,
                KINDS.iter().find(|(prefix, _)| name.starts_with(prefix)),
            ) {
                (true, _) => Connection::Wifi,
                (false, Some((_, kind))) => *kind,
                (false, None) => Connection::Other,
            }
        })
        .next();
    Ok(NetworkStatus {
        online: connection.is_some(),
        connection: connection.unwrap_or(Connection::Disconnected),
    })
}
