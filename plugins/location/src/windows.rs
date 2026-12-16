//! Windows: the WinRT `Geolocator`. Ported from robius-location's `src/sys/windows.rs`.

use std::sync::Mutex;

use parallax::gpui::Window;
use serde_json::json;
use windows::Devices::Geolocation::{
    GeolocationAccessStatus, Geolocator, Geoposition, PositionAccuracy, PositionChangedEventArgs,
    PositionStatus,
};
use windows::Foundation::TypedEventHandler;
use windows::core::Ref;

use crate::bridge::Answer;
use crate::{Error, events};

/// Nothing to close: Windows' own UI answers.
pub(crate) struct Open;

/// The geolocator whose `PositionChanged` is on, and its token.
static WATCHING: Mutex<Option<(Geolocator, i64)>> = Mutex::new(None);

fn failed(error: windows::core::Error) -> Error {
    Error::Failed(error.message())
}

fn locator(precise: bool) -> Result<Geolocator, Error> {
    let locator = Geolocator::new().map_err(failed)?;
    locator
        .SetDesiredAccuracy(if precise {
            PositionAccuracy::High
        } else {
            PositionAccuracy::Default
        })
        .map_err(failed)?;
    Ok(locator)
}

/// robius' `get_location`, as JSON.
fn fix(position: &Geoposition) -> Result<String, windows::core::Error> {
    let coordinate = position.Coordinate()?;
    let place = coordinate.Point()?.Position()?;
    let optional = |value: windows::core::Result<windows::Foundation::IReference<f64>>| {
        value.and_then(|value| value.Value()).ok()
    };
    Ok(json!({
        "latitude": place.Latitude,
        "longitude": place.Longitude,
        "accuracy": coordinate.Accuracy().ok(),
        "altitude": Some(place.Altitude).filter(|altitude| !altitude.is_nan()),
        "speed": optional(coordinate.Speed()),
        "heading": optional(coordinate.Heading()),
    })
    .to_string())
}

/// The person's answer, as robius' `request_authorization` reads it.
fn ask() -> Result<&'static str, Error> {
    Ok(
        match Geolocator::RequestAccessAsync()
            .map_err(failed)?
            .join()
            .map_err(failed)?
        {
            GeolocationAccessStatus::Allowed => "allowed",
            GeolocationAccessStatus::Denied => "blocked",
            _ => "refused",
        },
    )
}

fn state() -> Result<&'static str, Error> {
    Ok(
        match Geolocator::new()
            .map_err(failed)?
            .LocationStatus()
            .map_err(failed)?
        {
            PositionStatus::Disabled => "blocked",
            PositionStatus::NotAvailable => "restricted",
            _ => "allowed",
        },
    )
}

fn once(precise: bool) -> Result<String, Error> {
    let position = locator(precise)?
        .GetGeopositionAsync()
        .map_err(failed)?
        .join()
        .map_err(|_| Error::NoFix)?;
    fix(&position).map_err(failed)
}

fn follow(precise: bool) -> Result<(), Error> {
    let locator = locator(precise)?;
    let handler = TypedEventHandler::new(|_, args: Ref<'_, PositionChangedEventArgs>| {
        if let Ok(args) = args.ok()
            && let Ok(json) = args.Position().and_then(|position| fix(&position))
        {
            events::push("location", &json);
        }
        Ok(())
    });
    // Registration and the WATCHING insert are one step under the lock a `stop` also takes:
    // a stop can then never slip between them and leave fixes arriving after it answered.
    let mut watching = WATCHING
        .lock()
        .map_err(|_| Error::Failed("the location watch is poisoned".into()))?;
    let token = locator.PositionChanged(&handler).map_err(failed)?;
    if let Some((old, old_token)) = watching.replace((locator, token)) {
        old.RemovePositionChanged(old_token).ok();
    }
    Ok(())
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    _window: Option<&Window>,
) -> Result<Open, Error> {
    let precise = argument == Some("precise");
    let name = name.to_owned();
    // The WinRT calls block until the person or the sensor answers: off the main thread.
    std::thread::spawn(move || {
        let answer = match name.as_str() {
            "permission" => state().map(str::to_owned),
            "ask_permission" => ask().map(str::to_owned),
            "current" => once(precise),
            "start" => follow(precise).map(|()| "done".to_owned()),
            "stop" => {
                if let Some((locator, token)) = WATCHING.lock().ok().and_then(|mut w| w.take()) {
                    locator.RemovePositionChanged(token).ok();
                }
                Ok("done".to_owned())
            }
            _ => Err(Error::Failed("unknown call".into())),
        };
        send.send(answer).ok();
    });
    Ok(Open)
}

pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    Ok(())
}
