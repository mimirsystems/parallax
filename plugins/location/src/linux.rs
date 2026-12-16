//! Linux: the desktop's location portal, through ashpd. Follows `parallax-inlay-map`'s portal code (`src/linux.rs`, `locate`).

use std::sync::Mutex;

use ashpd::desktop::location::{Accuracy, CreateSessionOptions, LocationProxy};
use futures::StreamExt;
use futures::channel::oneshot;
use parallax::gpui::Window;
use serde_json::json;

use crate::bridge::Answer;
use crate::{Error, events};

/// Nothing to close: the portal's own UI answers.
pub(crate) struct Open;

/// Ends the running watch.
static STOP: Mutex<Option<oneshot::Sender<()>>> = Mutex::new(None);

/// The person moved, in metres: the portal's distance threshold.
const STEP: u32 = 5;

fn failed(error: ashpd::Error) -> Error {
    Error::Failed(error.to_string())
}

/// Opens the portal's session and asks for fixes; `None` when the person said no.
async fn open(
    accuracy: Accuracy,
) -> Result<(LocationProxy, ashpd::desktop::Session<LocationProxy>), Error> {
    let portal = LocationProxy::new().await.map_err(failed)?;
    let session = portal
        .create_session(
            CreateSessionOptions::default()
                .set_accuracy(accuracy)
                .set_distance_threshold(STEP),
        )
        .await
        .map_err(failed)?;
    Ok((portal, session))
}

fn fix(at: &ashpd::desktop::location::Location) -> String {
    json!({
        "latitude": at.latitude(),
        "longitude": at.longitude(),
        "accuracy": at.accuracy(),
        "altitude": at.altitude(),
        "speed": at.speed(),
        "heading": at.heading(),
        "time": at.timestamp().as_millis() as u64,
    })
    .to_string()
}

/// The portal asks the person when the session starts: the one question the desktop has.
async fn ask(accuracy: Accuracy) -> Result<&'static str, Error> {
    let (portal, session) = open(accuracy).await?;
    let request = portal.start(&session, None, Default::default()).await;
    let answer = match request.and_then(|request| request.response()) {
        Ok(_) => "allowed",
        Err(_) => "blocked",
    };
    session.close().await.map_err(failed)?;
    Ok(answer)
}

async fn once(accuracy: Accuracy) -> Result<String, Error> {
    let (portal, session) = open(accuracy).await?;
    let mut places = std::pin::pin!(portal.receive_location_updated().await.map_err(failed)?);
    portal
        .start(&session, None, Default::default())
        .await
        .and_then(|request| request.response())
        .map_err(|_| Error::NotAllowed)?;
    let first = places.next().await.map(|at| fix(&at)).ok_or(Error::NoFix);
    session.close().await.map_err(failed)?;
    first
}

async fn follow(accuracy: Accuracy, mut stop: oneshot::Receiver<()>) -> Result<(), Error> {
    let (portal, session) = open(accuracy).await?;
    let mut places = std::pin::pin!(portal.receive_location_updated().await.map_err(failed)?);
    portal
        .start(&session, None, Default::default())
        .await
        .and_then(|request| request.response())
        .map_err(|_| Error::NotAllowed)?;
    loop {
        let next = places.next();
        futures::pin_mut!(next);
        match futures::future::select(next, &mut stop).await {
            futures::future::Either::Left((Some(at), _)) => events::push("location", &fix(&at)),
            _ => break,
        }
    }
    session.close().await.map_err(failed)
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    _window: Option<&Window>,
) -> Result<Open, Error> {
    let accuracy = match argument {
        Some("precise") => Accuracy::Exact,
        _ => Accuracy::City,
    };
    match name {
        // The portal cannot say without asking.
        "permission" => drop(send.send(Ok("not_asked".into()))),
        "ask_permission" => {
            std::thread::spawn(move || {
                send.send(futures::executor::block_on(ask(accuracy)).map(str::to_owned))
                    .ok();
            });
        }
        "current" => {
            std::thread::spawn(move || {
                send.send(futures::executor::block_on(once(accuracy))).ok();
            });
        }
        "start" => {
            let (end, stop) = oneshot::channel();
            if let Ok(mut running) = STOP.lock() {
                // A second watch replaces the first.
                if let Some(old) = running.replace(end) {
                    old.send(()).ok();
                }
            }
            std::thread::spawn(move || {
                if let Err(error) = futures::executor::block_on(follow(accuracy, stop)) {
                    let (name, words) = error.native_name();
                    events::push("failed", &crate::failed_event_text(name, &words));
                }
            });
            send.send(Ok("done".into())).ok();
        }
        "stop" => {
            if let Some(end) = STOP.lock().ok().and_then(|mut running| running.take()) {
                end.send(()).ok();
            }
            send.send(Ok("done".into())).ok();
        }
        _ => return Err(Error::Failed("unknown call".into())),
    }
    Ok(Open)
}

pub(crate) fn watch(_window: Option<&Window>) -> Result<(), Error> {
    Ok(())
}
