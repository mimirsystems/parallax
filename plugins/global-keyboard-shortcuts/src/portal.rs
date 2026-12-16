//! Wayland: the desktop's GlobalShortcuts portal. The compositor shows its own dialog the first time and may let the
//! person pick another key than the one asked for; the shortcut stays bound until the app ends.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use ashpd::desktop::CreateSessionOptions;
use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use futures_util::StreamExt;
use futures_util::lock::Mutex;
use parallax::gpui::{App, BackgroundExecutor, Task};

use crate::Error;

/// Nothing to undo: the portal cannot unbind one shortcut. The app's callback is dropped with the registration.
pub(crate) struct Handle;

struct Portal {
    shortcuts: GlobalShortcuts,
    session: ashpd::desktop::Session<GlobalShortcuts>,
    _listener: Task<()>,
}

static PORTAL: LazyLock<Mutex<Option<Portal>>> = LazyLock::new(|| Mutex::new(None));
static NEXT: AtomicU64 = AtomicU64::new(0);

fn failed(error: ashpd::Error) -> Error {
    match error {
        ashpd::Error::Response(_) => Error::Refused(error.to_string()),
        error => Error::Failed(error.to_string()),
    }
}

async fn connect(executor: BackgroundExecutor) -> Result<Portal, Error> {
    let shortcuts = GlobalShortcuts::new().await.map_err(failed)?;
    let session = shortcuts
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(failed)?;
    let mut activated = shortcuts.receive_activated().await.map_err(failed)?;
    let listener = executor.spawn(async move {
        while let Some(activation) = activated.next().await {
            crate::emit(activation.shortcut_id().to_owned());
        }
    });
    Ok(Portal {
        shortcuts,
        session,
        _listener: listener,
    })
}

/// `Ctrl+Shift+K` as the shortcuts specification writes a trigger: modifiers `CTRL`, `ALT`, `SHIFT`, `LOGO`, the key as
/// its keysym name (a letter in lower case). A hint only: the compositor decides.
fn trigger(accelerator: &str) -> String {
    /// global-hotkey's words → the specification's.
    const MODIFIERS: [(&str, &str); 9] = [
        ("CTRL", "CTRL"),
        ("CONTROL", "CTRL"),
        ("CMDORCTRL", "CTRL"),
        ("COMMANDORCONTROL", "CTRL"),
        ("ALT", "ALT"),
        ("OPTION", "ALT"),
        ("SHIFT", "SHIFT"),
        ("SUPER", "LOGO"),
        ("META", "LOGO"),
    ];
    let words = accelerator
        .split('+')
        .map(|token| {
            let token = token.trim();
            match MODIFIERS
                .iter()
                .find(|(theirs, _)| theirs.eq_ignore_ascii_case(token))
            {
                Some((_, ours)) => (*ours).to_owned(),
                None if token.chars().count() == 1 => token.to_lowercase(),
                None => token.to_owned(),
            }
        })
        .collect::<Vec<_>>();
    words.join("+")
}

pub(crate) fn register_task(
    accelerator: &str,
    description: &str,
    cx: &App,
) -> Task<Result<(String, Handle), Error>> {
    if let Err(error) = crate::native::parse(accelerator) {
        return Task::ready(Err(error));
    }
    let id = format!("parallax-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let (trigger, description, executor) = (
        trigger(accelerator),
        description.to_owned(),
        cx.background_executor().clone(),
    );
    cx.background_executor().spawn(async move {
        let mut portal = PORTAL.lock().await;
        if portal.is_none() {
            *portal = Some(connect(executor).await?);
        }
        let Some(portal) = portal.as_ref() else {
            return Err(Error::Failed("no portal".into()));
        };
        let shortcut =
            NewShortcut::new(id.clone(), description).preferred_trigger(trigger.as_str());
        let request = portal
            .shortcuts
            .bind_shortcuts(
                &portal.session,
                &[shortcut],
                None,
                BindShortcutsOptions::default(),
            )
            .await
            .map_err(failed)?;
        request.response().map_err(failed)?;
        Ok((id, Handle))
    })
}
