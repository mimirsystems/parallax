//! Print a PDF with the OS's print dialog: UIKit's on iPhone, PDFKit's on the Mac, Android's print service, Windows's
//! common dialog and Linux's portal. The web answers [`Error::NotAvailable`]. Per target: README.md.

mod error;

#[cfg_attr(target_vendor = "apple", path = "apple.rs")]
#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(
    not(any(
        target_vendor = "apple",
        target_os = "android",
        target_os = "linux",
        windows
    )),
    path = "unsupported.rs"
)]
mod backend;

use std::path::Path;

use futures_channel::oneshot;
use parallax::gpui::{App, Task, Window};

pub use error::Error;

/// A native call's answer: the text it gave.
pub(crate) type Answer = oneshot::Sender<Result<String, Error>>;

/// `print_pdf`'s argument back apart: the path's UTF-8 byte length, the path, then the job name. Android and Apple parse it
/// in Java and Swift.
#[cfg(any(target_os = "linux", windows))]
pub(crate) fn print_args(argument: Option<&str>) -> (String, String) {
    let Some((len, rest)) = argument.unwrap_or_default().split_once('\n') else {
        return (String::new(), String::new());
    };
    let Ok(len) = len.parse::<usize>() else {
        return (String::new(), String::new());
    };
    match rest.get(..len) {
        Some(path) => (path.to_owned(), rest[len..].to_owned()),
        None => (String::new(), String::new()),
    }
}

/// Shows the OS's print dialog for the PDF at `path`, named `job_name` in the print queue. Ends when the document went to
/// the printer ([`Ok`]), or the person closed the dialog ([`Error::CancelledByPerson`]).
pub fn print_pdf(
    path: &Path,
    job_name: &str,
    window: &Window,
    cx: &mut App,
) -> Task<Result<(), Error>> {
    let Some(path) = path.to_str() else {
        return Task::ready(Err(Error::BadFile("the path is not UTF-8".into())));
    };
    let (send, answer) = oneshot::channel();
    // The path's byte length first, then the path, then the job name: either may hold a newline.
    let open = match backend::call(
        "print_pdf",
        Some(&format!("{}\n{path}{job_name}", path.len())),
        send,
        window,
    ) {
        Ok(open) => open,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.spawn(async move |_| {
        let _open = open;
        answer
            .await
            .unwrap_or(Err(Error::Failed("the OS never answered".into())))
            .map(drop)
    })
}
