//! What the device is mainly pointed with, probed once at start: fills the behaviour row's
//! [`PrimaryInput`], which picks the layout density. The probe only reads facts
//! (an OS call at the edge); [`DeviceInput::primary_input`] decides from them, keeping the row's value when nothing
//! was probed. How it works and how to override it: `docs/behaviour.md`.

use crate::behaviour::PrimaryInput;

/// What a device probe found. Each target probes what its OS can tell: Windows and Linux whether a touch screen is
/// attached, the web what the browser's primary pointer is; macOS, iOS and Android have no probe (their rows are
/// right for every device).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceInput {
    /// No probe on this target, or the probe could not tell: the row's value holds.
    Unprobed,
    /// A touch screen is attached (Windows: `SM_MAXIMUMTOUCHES` > 0; Linux: an input device udev tagged
    /// `ID_INPUT_TOUCHSCREEN`, the tag libinput and so every compositor's touch seat read).
    TouchScreen,
    /// Input devices were found and none is a touch screen.
    NoTouchScreen,
    /// The browser has a coarse pointer (a touch screen), even beside a mouse: `(any-pointer: coarse)` matches.
    CoarsePointer,
    /// The browser's pointers are all fine: `(any-pointer: fine)` matches and no coarse one does.
    FinePointer,
}

impl DeviceInput {
    /// The device's primary input: what the probe found, or `row` (the behaviour table's value) when it found
    /// nothing. A touch screen wins over a mouse beside it, so a touch laptop gets touch's room.
    pub const fn primary_input(self, row: PrimaryInput) -> PrimaryInput {
        // Fact → input. Add a row with a new fact.
        match self {
            DeviceInput::Unprobed => row,
            DeviceInput::TouchScreen | DeviceInput::CoarsePointer => PrimaryInput::Touch,
            DeviceInput::NoTouchScreen | DeviceInput::FinePointer => PrimaryInput::FinePointer,
        }
    }

    /// Asks the OS. Cheap on Windows and the web (one call); on Linux it reads udev's input device records under
    /// `/run/udev/data` (a sandbox without them is [`DeviceInput::Unprobed`]).
    pub fn probe() -> Self {
        cfg_select! {
            windows => {
                use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_MAXIMUMTOUCHES};
                // SAFETY: GetSystemMetrics reads a system value; it takes no pointers and has no preconditions.
                let touches = unsafe { GetSystemMetrics(SM_MAXIMUMTOUCHES) };
                if touches > 0 { DeviceInput::TouchScreen } else { DeviceInput::NoTouchScreen }
            }
            target_os = "linux" => {
                // udev names an input device's record `c13:<minor>` (char major 13: input) and sets
                // `ID_INPUT_TOUCHSCREEN=1` on touch screens (its input_id builtin).
                let Ok(entries) = std::fs::read_dir("/run/udev/data") else {
                    return DeviceInput::Unprobed;
                };
                let records: Vec<String> = entries
                    .flatten()
                    .filter(|entry| entry.file_name().to_string_lossy().starts_with("c13:"))
                    .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
                    .collect();
                let touch_screen = records
                    .iter()
                    .any(|record| record.lines().any(|line| line == "E:ID_INPUT_TOUCHSCREEN=1"));
                // (any input device, a touch screen among them) → fact. No records: udev is not visible here.
                match (!records.is_empty(), touch_screen) {
                    (false, _) => DeviceInput::Unprobed,
                    (true, true) => DeviceInput::TouchScreen,
                    (true, false) => DeviceInput::NoTouchScreen,
                }
            }
            target_family = "wasm" => {
                // `any-pointer`, not `pointer` (the primary one's): a touch screen beside a mouse counts, as natively.
                let matches = |query: &str| {
                    web_sys::window()
                        .and_then(|window| window.match_media(query).ok().flatten())
                        .is_some_and(|list| list.matches())
                };
                // Media query → fact, first match wins. No pointer at all keeps the row.
                [
                    ("(any-pointer: coarse)", DeviceInput::CoarsePointer),
                    ("(any-pointer: fine)", DeviceInput::FinePointer),
                ]
                .into_iter()
                .find(|(query, _)| matches(query))
                .map_or(DeviceInput::Unprobed, |(_, device)| device)
            }
            _ => DeviceInput::Unprobed,
        }
    }
}
