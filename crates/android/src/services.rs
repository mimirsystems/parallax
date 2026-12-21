//! GPUI's prompt, `open_url` and file prompts on Android: the Rust end of Java's `DialogModule` (React Native's),
//! `UrlLauncher` (Flutter's) and `FilePicker` (Tauri's and Expo's), which each `ParallaxActivity` holds. Answers come
//! back later, on their own looper turns, through `nativeDialogResult` / `nativePathsResult` with the token the request
//! was opened under (docs/android-dialogs.md).

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use futures::channel::oneshot;
use gpui::{PathFilter, PromptButton};
use jni::{
    JNIEnv,
    objects::{JObject, JObjectArray, JString, JValue},
    sys::jint,
};

use crate::{
    Error,
    activity_window::ActivityWindow,
    dialog::{Alert, Layout, Outcome, Slot},
    host::Shell,
    jni_helpers::{framed, optional_string, read_string_array, string_array},
};

type PathsSender = oneshot::Sender<anyhow::Result<Option<Vec<PathBuf>>>>;
type NewPathSender = oneshot::Sender<anyhow::Result<Option<PathBuf>>>;

static TREE_URI: std::sync::OnceLock<std::sync::Mutex<Option<String>>> = std::sync::OnceLock::new();
fn tree_uri_slot() -> &'static std::sync::Mutex<Option<String>> {
    TREE_URI.get_or_init(|| std::sync::Mutex::new(None))
}
/// Takes a tree URI returned by ACTION_OPEN_DOCUMENT_TREE, if one was captured.
pub fn take_picked_tree_uri() -> Option<String> {
    tree_uri_slot().lock().ok().and_then(|mut slot| slot.take())
}
/// Clears any pending captured tree URI.
pub fn clear_picked_tree_uri() {
    if let Ok(mut slot) = tree_uri_slot().lock() {
        *slot = None;
    }
}
fn set_picked_tree_uri(uri: Option<String>) {
    if let Ok(mut slot) = tree_uri_slot().lock() {
        *slot = uri;
    }
}

/// A request Java answers later, and where its answer goes.
pub(crate) enum Request {
    Prompt {
        alert: Alert,
        answer: oneshot::Sender<usize>,
    },
    Paths(PathsSender),
    NewPath(NewPathSender),
}

/// The requests Java has not answered yet, by token. Lives in the [`Shell`]: Java's static natives carry only the
/// token, so the main-thread host is the one place to find them.
#[derive(Default)]
pub(crate) struct Requests {
    next: Cell<jint>,
    open: RefCell<BTreeMap<jint, Request>>,
}

impl Requests {
    fn open(&self, request: Request) -> jint {
        let token = self.next.get();
        self.next.set(token.wrapping_add(1));
        self.open.borrow_mut().insert(token, request);
        token
    }

    fn take(&self, token: jint) -> Option<Request> {
        self.open.borrow_mut().remove(&token)
    }
}

/// Runs `f` on the `ParallaxActivity` field `field` (of JNI type `class`) of `window`'s Activity. A Java exception
/// becomes an error and is cleared.
fn call_module<T>(
    window: &ActivityWindow,
    field: &str,
    class: &str,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>,
) -> Result<T, Error> {
    crate::native_view::with_activity_of(window, |env, activity| {
        framed(env, |env| {
            let module = env.get_field(activity, field, class)?.l()?;
            f(env, &module)
        })
    })?
    .map_err(Error::Jni)
}

/// `PlatformWindow::prompt`: an alert on `window`'s Activity. `None` (GPUI draws its own) for no answers or when Java
/// cannot show one (the Activity is finishing).
pub(crate) fn prompt(
    shell: &Shell,
    window: &ActivityWindow,
    msg: &str,
    detail: Option<&str>,
    answers: &[PromptButton],
) -> Option<oneshot::Receiver<usize>> {
    let alert = Alert::new(answers)?;
    let label = |slot| {
        alert
            .button(slot)
            .map(|index| answers[index].label().to_string())
    };
    let [positive, negative, neutral] = [Slot::Positive, Slot::Negative, Slot::Neutral].map(label);
    let list = matches!(alert.layout, Layout::List(_));
    let cancelable = alert.cancel.is_some();
    let (answer, receiver) = oneshot::channel();
    let token = shell.requests.open(Request::Prompt { alert, answer });
    let shown = call_module(
        window,
        "dialogModule",
        "Lio/github/xuckless/parallax/DialogModule;",
        |env, module| {
            let title = optional_string(env, Some(msg))?;
            // Android shows a message or a list, never both (DialogModule): a list drops `detail`.
            let message = optional_string(env, detail.filter(|_| !list))?;
            let positive = optional_string(env, positive.as_deref())?;
            let negative = optional_string(env, negative.as_deref())?;
            let neutral = optional_string(env, neutral.as_deref())?;
            let items = if list {
                JObject::from(string_array(
                    env,
                    answers.iter().map(|answer| answer.label().as_ref()),
                )?)
            } else {
                JObject::null()
            };
            env.call_method(
                module,
                "showAlertForNative",
                "(ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Z)Z",
                &[
                    JValue::Int(token),
                    JValue::Object(&title),
                    JValue::Object(&message),
                    JValue::Object(&positive),
                    JValue::Object(&negative),
                    JValue::Object(&neutral),
                    JValue::Object(&items),
                    JValue::Bool(u8::from(cancelable)),
                ],
            )?
            .z()
        },
    );
    match shown {
        Ok(true) => Some(receiver),
        Ok(false) => {
            shell.requests.take(token);
            None
        }
        Err(error) => {
            shell.requests.take(token);
            log::error!("parallax: cannot show an alert: {error}");
            None
        }
    }
}

/// `Platform::open_url` on the newest Activity: an `ACTION_VIEW` intent, logged when no app takes it.
pub(crate) fn open_url(shell: &Shell, url: &str) {
    let Some(window) = shell.newest_window() else {
        return log::warn!("parallax: open_url before any Activity: {url}");
    };
    let launched = call_module(
        &window,
        "urlLauncher",
        "Lio/github/xuckless/parallax/UrlLauncher;",
        |env, launcher| {
            let url = env.new_string(url)?;
            env.call_method(
                launcher,
                "launchUrl",
                "(Ljava/lang/String;)Z",
                &[JValue::Object(&url)],
            )?
            .z()
        },
    );
    match launched {
        Ok(true) => {}
        Ok(false) => log::warn!("parallax: no app opens {url}"),
        Err(error) => log::error!("parallax: cannot open {url}: {error}"),
    }
}

/// A file prompt Java can show: what to ask and where its answer goes.
pub(crate) enum FilePrompt<'a> {
    Open {
        multiple: bool,
        answer: PathsSender,
    },
    Save {
        suggested_name: Option<&'a str>,
        answer: NewPathSender,
    },
}

/// What Java's `FilePicker` is asked to show: a [`FilePrompt`] without its sender, which waits in [`Request`].
enum Ask<'a> {
    Open { multiple: bool },
    Save { suggested_name: Option<&'a str> },
    Tree,
}

/// `Platform::prompt_for_paths` / `prompt_for_new_path` on the newest Activity: the storage access framework, through
/// `FilePicker`. `filters` are extensions or MIME types (Tauri's rule). Errors go to the prompt's own sender.
pub(crate) fn prompt_for_file(shell: &Shell, prompt: FilePrompt, filters: &[String]) {
    let (request, ask) = match prompt {
        FilePrompt::Open { multiple, answer } => (Request::Paths(answer), Ask::Open { multiple }),
        FilePrompt::Save {
            suggested_name,
            answer,
        } => (Request::NewPath(answer), Ask::Save { suggested_name }),
    };
    let token = shell.requests.open(request);
    let shown = shell
        .newest_window()
        .ok_or(Error::NoActivityForWindow)
        .and_then(|window| {
            call_module(
                &window,
                "filePicker",
                "Lio/github/xuckless/parallax/FilePicker;",
                |env, picker| {
                    let filters = string_array(env, filters.iter().map(String::as_str))?;
                    match ask {
                        Ask::Open { multiple } => env.call_method(
                            picker,
                            "showFilePicker",
                            "(IZ[Ljava/lang/String;)Z",
                            &[
                                JValue::Int(token),
                                JValue::Bool(u8::from(multiple)),
                                JValue::Object(&filters),
                            ],
                        ),
                        Ask::Save { suggested_name } => {
                            let name = optional_string(env, suggested_name)?;
                            env.call_method(
                                picker,
                                "showSaveDialog",
                                "(ILjava/lang/String;[Ljava/lang/String;)Z",
                                &[
                                    JValue::Int(token),
                                    JValue::Object(&name),
                                    JValue::Object(&filters),
                                ],
                            )
                        }
                        Ask::Tree => env.call_method(
                            picker,
                            "showOpenDocumentTree",
                            "(I)Z",
                            &[JValue::Int(token)],
                        )
                    }?
                    .z()
                },
            )
        });
    match shown {
        Ok(true) => {}
        Ok(false) => send_paths(shell, token, Err(Error::Busy("a file prompt").into())),
        Err(error) => send_paths(shell, token, Err(error.into())),
    }
}

/// Opens ACTION_OPEN_DOCUMENT_TREE through the Activity's `FilePicker`.
/// The result is delivered as a single URI string path (content://...) or cancel.
pub(crate) fn prompt_for_tree(shell: &Shell, answer: PathsSender) {
    let token = shell.requests.open(Request::Paths(answer));
    let shown = shell
        .newest_window()
        .ok_or(Error::NoActivityForWindow)
        .and_then(|window| {
            call_module(
                &window,
                "filePicker",
                "Lio/github/xuckless/parallax/FilePicker;",
                |env, picker| {
                    env.call_method(
                        picker,
                        "showOpenDocumentTree",
                        "(I)Z",
                        &[JValue::Int(token)],
                    )?
                    .z()
                },
            )
        });
    match shown {
        Ok(true) => {}
        Ok(false) => send_paths(shell, token, Err(Error::Busy("a file prompt").into())),
        Err(error) => send_paths(shell, token, Err(error.into())),
    }
}

/// Starts ACTION_OPEN_DOCUMENT_TREE on the window's Activity. The selected tree URI is
/// stored globally and can be retrieved with [`take_picked_tree_uri()`].
pub(crate) fn start_open_document_tree(window: &ActivityWindow) -> Result<(), Error> {
    clear_picked_tree_uri();
    let started = call_module(
        window,
        "filePicker",
        "Lio/github/xuckless/parallax/FilePicker;",
        |env, picker| {
            env.call_method(
                picker,
                "showOpenDocumentTree",
                "(I)Z",
                &[JValue::Int(-1)],
            )?
            .z()
        },
    )?;
    if started {
        Ok(())
    } else {
        Err(Error::Busy("a file prompt"))
    }
}

/// [`crate::commit_saved_file`]: `FilePicker.commitSavedFile` on `window`'s Activity, which answers null once the copy
/// is written or why it is not.
pub(crate) fn commit_saved_file(window: &ActivityWindow, path: &Path) -> Result<(), Error> {
    let failure = call_module(
        window,
        "filePicker",
        "Lio/github/xuckless/parallax/FilePicker;",
        |env, picker| {
            let path = env.new_string(path.to_string_lossy())?;
            let failure = env
                .call_method(
                    picker,
                    "commitSavedFile",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    &[JValue::Object(&path)],
                )?
                .l()?;
            if failure.is_null() {
                return Ok(None);
            }
            Ok(Some(String::from(env.get_string(&JString::from(failure))?)))
        },
    )?;
    match failure {
        None => Ok(()),
        Some(message) => Err(Error::Documents(message)),
    }
}

/// What `FilePicker` takes for `filters`: every MIME type, then every extension (Java's `parseFiltersOption` maps an
/// extension to its MIME type and drops repeats). SAF filters by MIME type only, so filter names are not shown.
pub(crate) fn filter_types(filters: &[PathFilter]) -> Vec<String> {
    let mime = filters.iter().flat_map(|filter| &filter.mime);
    let extensions = filters.iter().flat_map(|filter| &filter.extensions);
    mime.chain(extensions).map(ToString::to_string).collect()
}

/// `nativeDialogResult`: the alert opened under `token` was answered.
pub(crate) fn dialog_result(shell: &Shell, token: jint, action: &str, which: jint) {
    let Some(Request::Prompt { alert, answer }) = shell.requests.take(token) else {
        return log::error!("parallax: alert answer for no open alert ({token})");
    };
    match Outcome::from_java(action, which).and_then(|outcome| alert.answer(outcome)) {
        // The receiver may be gone (the window closed): nothing waits then.
        Some(index) => drop(answer.send(index)),
        None => log::info!("parallax: alert {token} closed without an answer"),
    }
}

/// `nativePathsResult`: the file prompt opened under `token` was answered with `paths`, a cancel (`None`) or Java's
/// error message. Token -1 is reserved for the tree-URI picker and is stored globally.
pub(crate) fn paths_result(
    shell: &Shell,
    token: jint,
    paths: Result<Option<Vec<PathBuf>>, String>,
) {
    if token == -1 {
        let uri = paths
            .ok()
            .flatten()
            .and_then(|mut v| v.pop())
            .map(|p| p.to_string_lossy().into_owned());
        set_picked_tree_uri(uri);
        return;
    }
    send_paths(
        shell,
        token,
        paths.map_err(|message| Error::Documents(message).into()),
    );
}

/// Answers the file prompt opened under `token`. A new-path prompt takes the first path.
fn send_paths(shell: &Shell, token: jint, paths: anyhow::Result<Option<Vec<PathBuf>>>) {
    // The receivers may be gone (the app stopped waiting): nothing waits then.
    match shell.requests.take(token) {
        Some(Request::Paths(answer)) => drop(answer.send(paths)),
        Some(Request::NewPath(answer)) => {
            let path = paths.map(|paths| paths.and_then(|paths| paths.into_iter().next()));
            drop(answer.send(path));
        }
        Some(Request::Prompt { .. }) | None => {
            log::error!("parallax: file prompt answer for no open file prompt ({token})");
        }
    }
}

/// Java's `String[] paths, String error` as [`paths_result`] takes them: both null is a cancel.
pub(crate) fn paths_from_java(
    env: &mut JNIEnv,
    paths: &JObjectArray,
    error: &JString,
) -> jni::errors::Result<Result<Option<Vec<PathBuf>>, String>> {
    if !error.is_null() {
        return Ok(Err(env.get_string(error)?.into()));
    }
    if paths.is_null() {
        return Ok(Ok(None));
    }
    let paths = read_string_array(env, paths)?;
    Ok(Ok(Some(paths.into_iter().map(PathBuf::from).collect())))
}
