//! File and image pickers: open, save, photos. Filters are GPUI's `PathFilter` (fork patch 0128,
//! docs/os-dialogs.md); where the `FileFilters` route is not `Native`, a picker shows every file.

use std::path::{Path, PathBuf};

use parallax::gpui::AppContext as _;
#[cfg(target_family = "wasm")]
use parallax::gpui::AsyncApp;
use parallax::gpui::{App, PathFilter, Task, Window};

use crate::pending::{self, Answer};
use crate::{Error, Item, native};

/// Where a picked file's bytes are.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum FileSource {
    /// A file on disk: the picked file on desktops, a copy in the app's cache on Android and iOS.
    Path(PathBuf),
    /// A browser `File`, which has no path.
    #[cfg(target_family = "wasm")]
    Web(web_sys::File),
}

/// A file the person picked.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct PickedFile {
    /// Its name, without a directory.
    pub name: String,
    /// Its MIME type where the OS gives one (Android, iOS, the web); `None` on desktops.
    pub mime: Option<String>,
    /// Where its bytes are.
    pub source: FileSource,
}

impl PickedFile {
    fn at(path: PathBuf) -> Self {
        Self {
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            mime: None,
            source: FileSource::Path(path),
        }
    }

    /// Reads the whole file, off the main thread.
    pub fn read(&self, cx: &App) -> Task<Result<Vec<u8>, Error>> {
        match &self.source {
            FileSource::Path(path) => {
                let path = path.clone();
                cx.background_spawn(async move {
                    std::fs::read(&path).map_err(|error| Error::Os(error.to_string()))
                })
            }
            #[cfg(target_family = "wasm")]
            FileSource::Web(file) => {
                let promise = file.array_buffer();
                cx.spawn(async move |_: &mut AsyncApp| {
                    let buffer = wasm_bindgen_futures::JsFuture::from(promise)
                        .await
                        .map_err(|error| Error::Os(format!("{error:?}")))?;
                    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
                })
            }
        }
    }
}

/// Files to open ([`pick_files`]).
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct FilePick {
    /// Whether the person may pick more than one.
    pub multiple: bool,
    /// The file types offered; none offers every file.
    pub filters: Vec<PathFilter>,
}

impl FilePick {
    /// One file of any type.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets the person pick more than one.
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Offers a file type.
    pub fn filter(mut self, filter: PathFilter) -> Self {
        self.filters.push(filter);
        self
    }
}

/// A file to save ([`save_file`]): the app's bytes, written where the person says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SaveFile {
    /// The name the dialog suggests.
    pub suggested_name: String,
    /// The file types offered to save as; the first is preselected.
    pub filters: Vec<PathFilter>,
    /// What to write.
    pub contents: Vec<u8>,
}

impl SaveFile {
    /// Saves `contents`, suggesting `suggested_name`.
    pub fn new(suggested_name: impl Into<String>, contents: Vec<u8>) -> Self {
        Self {
            suggested_name: suggested_name.into(),
            filters: Vec::new(),
            contents,
        }
    }

    /// Offers a file type to save as.
    pub fn filter(mut self, filter: PathFilter) -> Self {
        self.filters.push(filter);
        self
    }
}

/// A saved file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SavedFile {
    /// Its name, without a directory.
    pub name: String,
    /// Where it was written; `None` where the OS keeps that from the app (a browser download).
    pub path: Option<PathBuf>,
}

/// Which media [`pick_images`] offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImageKinds {
    /// Photos and pictures.
    Images,
    /// Videos.
    Videos,
    /// Both.
    Both,
}

/// Photos or videos to pick ([`pick_images`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImagePick {
    /// What to offer.
    pub kinds: ImageKinds,
    /// At most this many; `None` is no limit, `Some(1)` a single pick. `Some(0)` is [`Error::Invalid`].
    pub limit: Option<usize>,
}

impl ImagePick {
    /// One item of `kinds`.
    pub fn new(kinds: ImageKinds) -> Self {
        Self {
            kinds,
            limit: Some(1),
        }
    }

    /// At most `limit` items (`None`: no limit).
    pub fn limit(mut self, limit: Option<usize>) -> Self {
        self.limit = limit;
        self
    }
}

/// The desktop filters for each kind (Flutter's image_picker_{macos,windows,linux} hand the file picker the same
/// rule). To widen a kind: add extensions to its row. iOS picks from the photo library instead (ios.rs).
#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
const MEDIA: [(&str, &[&str], &str); 2] = [
    (
        "Images",
        &["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "tiff"],
        "image/*",
    ),
    (
        "Videos",
        &["mp4", "mov", "m4v", "webm", "mkv", "avi"],
        "video/*",
    ),
];

#[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
pub(crate) fn media_filters(kinds: ImageKinds) -> Vec<PathFilter> {
    let wanted: &[&str] = match kinds {
        ImageKinds::Images => &["Images"],
        ImageKinds::Videos => &["Videos"],
        ImageKinds::Both => &["Images", "Videos"],
    };
    MEDIA
        .iter()
        .filter(|(name, ..)| wanted.contains(name))
        .map(|(name, extensions, mime)| {
            PathFilter::new(*name)
                .extensions(extensions.iter().copied())
                .mime([*mime])
        })
        .collect()
}

fn files(answer: Answer) -> Option<Vec<PickedFile>> {
    match answer {
        Answer::Files(files) => Some(files),
        _ => None,
    }
}

/// A picker's failure as this crate's error: on Linux the picker fails only when no FileChooser portal answers.
fn picker_error(error: impl std::fmt::Display) -> Error {
    let reason = error.to_string();
    match cfg!(target_os = "linux") {
        true => Error::Unavailable { reason },
        false => Error::Os(reason),
    }
}

/// The pickers through GPUI's own file prompts (with the filters, fork patches 0128 and 0140–0142): every target's
/// but the web's, which has none (web.rs).
#[cfg_attr(target_family = "wasm", allow(dead_code))]
pub(crate) mod os {
    use std::path::PathBuf;

    use parallax::gpui::{App, AsyncApp, PathFilter, PathPromptOptions, Window};

    use super::{PickedFile, media_filters, picker_error, saved, write};
    use crate::pending::{self, Answer, Outcome, Token};
    use crate::{Error, FilePick, ImagePick, SaveFile};

    /// GPUI's open dialog, answered into `token`.
    fn open_paths(cx: &mut App, token: Token, multiple: bool, filters: Vec<PathFilter>) {
        let options = PathPromptOptions {
            files: true,
            directories: false,
            multiple,
            prompt: None,
        };
        let chosen = cx.prompt_for_paths_filtered(options, filters);
        cx.spawn(async move |_: &mut AsyncApp| {
            let outcome = match chosen.await {
                Ok(Ok(Some(paths))) => Outcome::Done(Answer::Files(
                    paths.into_iter().map(PickedFile::at).collect(),
                )),
                Ok(Ok(None)) | Err(_) => Outcome::Cancelled,
                Ok(Err(error)) => Outcome::Failed(picker_error(error)),
            };
            pending::finish(token, outcome);
        })
        .detach();
    }

    pub(crate) fn pick_files(
        token: Token,
        _: &mut Window,
        cx: &mut App,
        pick: FilePick,
    ) -> Result<(), Error> {
        open_paths(cx, token, pick.multiple, pick.filters);
        Ok(())
    }

    /// The open dialog with media filters (Flutter's image_picker on desktops).
    #[cfg_attr(any(target_os = "ios", target_os = "android"), allow(dead_code))]
    pub(crate) fn pick_images(
        token: Token,
        _: &mut Window,
        cx: &mut App,
        pick: ImagePick,
    ) -> Result<(), Error> {
        open_paths(cx, token, pick.limit != Some(1), media_filters(pick.kinds));
        Ok(())
    }

    /// GPUI's save dialog, then the write; answers `Saved` only once the bytes are where the person said (on
    /// Android: copied into the picked document too, `parallax::android::commit_saved_file`).
    pub(crate) fn save_file(
        token: Token,
        window: &mut Window,
        cx: &mut App,
        save: SaveFile,
    ) -> Result<(), Error> {
        // The dialog opens in the home folder; the OS remembers the last one where it can.
        let start = std::env::home_dir().unwrap_or_default();
        let chosen =
            cx.prompt_for_new_path_filtered(&start, Some(&save.suggested_name), save.filters);
        let contents = save.contents;
        let background = cx.background_executor().clone();
        #[cfg_attr(not(target_os = "android"), allow(unused_variables))]
        let handle = window.window_handle();
        cx.spawn(async move |cx: &mut AsyncApp| {
            let path: PathBuf = match chosen.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) | Err(_) => return pending::finish(token, Outcome::Cancelled),
                Ok(Err(error)) => {
                    return pending::finish(token, Outcome::Failed(picker_error(error)));
                }
            };
            let written = background.spawn(write(path.clone(), contents)).await;
            #[cfg(target_os = "android")]
            let written = written.and_then(|()| {
                handle
                    .update(cx, |_, window, _| {
                        parallax::android::commit_saved_file(window, &path)
                    })
                    .map_err(|_| Error::NoWindow)?
                    .map_err(|error| Error::Os(error.to_string()))
            });
            #[cfg(not(target_os = "android"))]
            let _ = cx;
            let outcome = match written {
                Ok(()) => Outcome::Done(Answer::Saved(saved(&path))),
                Err(error) => Outcome::Failed(error),
            };
            pending::finish(token, outcome);
        })
        .detach();
        Ok(())
    }
}

/// Shows the OS's open dialog. Answers the picked files; an empty list when the person dismissed it. No widget
/// file browser stands in: the route is `Native` or `Unsupported` (route.rs checks).
pub fn pick_files(
    window: &mut Window,
    cx: &mut App,
    pick: FilePick,
) -> Task<Result<Vec<PickedFile>, Error>> {
    pending::present(
        window,
        cx,
        Item::PickFiles,
        move |_, token, window, cx| native::pick_files(token, window, cx, pick),
        files,
        Vec::new(),
    )
}

/// Shows the OS's photo picker (the open dialog with image and video filters on desktops). Answers the picked
/// items; an empty list when the person dismissed it. `limit` above 1 allows several where the OS counts them.
pub fn pick_images(
    window: &mut Window,
    cx: &mut App,
    pick: ImagePick,
) -> Task<Result<Vec<PickedFile>, Error>> {
    // 0 is "no limit" to PHPicker and Android's picker but one to others: refused here so every platform agrees.
    if pick.limit == Some(0) {
        return Task::ready(Err(Error::Invalid {
            reason: "pick_images: limit is Some(0). Use None for no limit.".into(),
        }));
    }
    // iOS: the photo library's PHPicker; Android: the photo picker (image-picker's launchImageLibrary); elsewhere
    // the file picker with media filters.
    pending::present(
        window,
        cx,
        Item::PickImages,
        move |_, token, window, cx| native::pick_images(token, window, cx, pick),
        files,
        Vec::new(),
    )
}

/// Shows the OS's save dialog and writes `save.contents` where the person chose. Answers the saved file once it is
/// written, or `None` when the person dismissed the dialog.
pub fn save_file(
    window: &mut Window,
    cx: &mut App,
    save: SaveFile,
) -> Task<Result<Option<SavedFile>, Error>> {
    pending::present(
        window,
        cx,
        Item::SaveFile,
        move |_, token, window, cx| native::save_file(token, window, cx, save),
        |answer| match answer {
            Answer::Saved(saved) => Some(Some(saved)),
            _ => None,
        },
        None,
    )
}

#[cfg_attr(target_family = "wasm", allow(dead_code))]
async fn write(path: PathBuf, contents: Vec<u8>) -> Result<(), Error> {
    std::fs::write(&path, contents).map_err(|error| Error::Os(error.to_string()))
}

#[cfg_attr(target_family = "wasm", allow(dead_code))]
fn saved(path: &Path) -> SavedFile {
    SavedFile {
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: Some(path.to_path_buf()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_filter_rows() {
        // (kinds, the filters' names and MIME types)
        let rows = [
            (ImageKinds::Images, vec![("Images", "image/*")]),
            (ImageKinds::Videos, vec![("Videos", "video/*")]),
            (
                ImageKinds::Both,
                vec![("Images", "image/*"), ("Videos", "video/*")],
            ),
        ];
        for (kinds, want) in rows {
            let got: Vec<(String, String)> = media_filters(kinds)
                .iter()
                .map(|f| (f.name.to_string(), f.mime.join(",")))
                .collect();
            let want: Vec<(String, String)> = want
                .iter()
                .map(|(n, m)| (n.to_string(), m.to_string()))
                .collect();
            assert_eq!(got, want, "{kinds:?}");
        }
    }
}
