/// Which family of OS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Os {
    /// Android.
    Android,
    /// iPhone and iPad.
    Ios,
    /// A Mac.
    MacOs,
    /// Windows.
    Windows,
    /// Linux and the other Unixes.
    Linux,
    /// A browser (whatever OS it runs on).
    Web,
}

/// The device and what runs on it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeviceInfo {
    /// The OS family.
    pub os: Os,
    /// The OS's version as it writes it (`15.1`, `10.0.22631`, `14`, the distribution's `VERSION_ID`), when it says.
    pub os_version: Option<String>,
    /// The maker (`Apple`, `samsung`, `LENOVO`), when it says. Never in a browser.
    pub manufacturer: Option<String>,
    /// The model as the OS names it (`iPhone15,2`, `Pixel 8`, `MacBookPro18,3`), when it says. Never in a browser.
    pub model: Option<String>,
    /// The person's first language, a BCP 47 tag (`en-US`); `und` when the OS has none set.
    pub language: String,
    /// All the person's languages, most preferred first.
    pub languages: Vec<String>,
}

/// How the device is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Connection {
    /// Wi-Fi.
    Wifi,
    /// A mobile network.
    Cellular,
    /// A cable.
    Ethernet,
    /// Something else, or the OS does not say which.
    Other,
    /// Not connected.
    Disconnected,
}

/// Whether the device is online.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NetworkStatus {
    /// Whether the device can reach the internet: on Android and Windows the OS has checked it; on a Mac and iPhone it
    /// is the route to the internet, on Linux a link that is up, in a browser `navigator.onLine`. A captive portal can
    /// still say yes.
    pub online: bool,
    /// How it is connected.
    pub connection: Connection,
}

/// A POSIX locale (`en_US.UTF-8`, `de_DE@euro`) as a BCP 47 tag (`en-US`, `de-DE`); `None` for `C`, `POSIX` and empty.
#[allow(dead_code, reason = "only Linux reads POSIX locales")]
pub(crate) fn bcp47_from_posix(locale: &str) -> Option<String> {
    let language = locale.split(['.', '@']).next().unwrap_or_default();
    match language {
        "" | "C" | "POSIX" => None,
        language => Some(language.replace('_', "-")),
    }
}
