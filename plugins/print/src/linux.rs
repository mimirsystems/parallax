//! Linux: the desktop's print portal, through ashpd. Follows ashpd's own print example (`PreparePrint`, then `Print` with the
//! token), at gpui_linux's ashpd (one ashpd in the build). The desktop shows its own dialog; no GTK is linked.

use std::fs::File;

use ashpd::desktop::print::{PreparePrintOptions, PrintOptions, PrintProxy};
use parallax::gpui::Window;

use crate::{Answer, Error};

/// Nothing to close: the portal's own dialog answers.
pub(crate) struct Open;

fn failed(error: ashpd::Error) -> Error {
    match error {
        ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled) => {
            Error::CancelledByPerson
        }
        other => Error::Failed(other.to_string()),
    }
}

/// Shows the dialog, then hands the file to the printer the person picked.
async fn print(path: &str, job_name: &str) -> Result<(), Error> {
    let file = File::open(path).map_err(|error| Error::BadFile(error.to_string()))?;
    let portal = PrintProxy::new().await.map_err(failed)?;
    let prepared = portal
        .prepare_print(
            None,
            job_name,
            Default::default(),
            Default::default(),
            PreparePrintOptions::default().set_modal(true),
        )
        .await
        .and_then(|request| request.response())
        .map_err(failed)?;
    portal
        .print(
            None,
            job_name,
            &file,
            PrintOptions::default()
                .set_token(prepared.token)
                .set_modal(true),
        )
        .await
        .map_err(failed)?;
    Ok(())
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    _window: &Window,
) -> Result<Open, Error> {
    if name != "print_pdf" {
        return Err(Error::NotAvailable);
    }
    // The path first, then the job name, a line each.
    let (path, job_name) = argument
        .unwrap_or_default()
        .split_once('\n')
        .unwrap_or_default();
    let (path, job_name) = (path.to_owned(), job_name.to_owned());
    std::thread::spawn(move || {
        send.send(futures::executor::block_on(print(&path, &job_name)).map(|()| "done".to_owned()))
            .ok();
    });
    Ok(Open)
}
