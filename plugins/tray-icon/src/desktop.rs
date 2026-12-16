//! Windows, macOS and Linux, through tray-icon (Tauri, MIT OR Apache-2.0).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, Once, PoisonError};

use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures_util::StreamExt;
use futures_util::lock::Mutex as AsyncMutex;
use parallax::gpui::{App, Task};
use parallax::{AppAction, AppOpened, OpenedBy, deliver_app_opened};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::{Error, IconBounds, TrayButton, TrayConfig, TrayEvent, TrayImage, TrayMenuItem};

/// tray-icon's two handlers are set once for the process and run on whichever thread the OS calls from; both send here,
/// and the one pump task on the main thread reads.
enum Raw {
    Tray(TrayIconEvent),
    Menu(MenuEvent),
}

struct Events {
    send: UnboundedSender<(u64, Raw)>,
    receive: AsyncMutex<UnboundedReceiver<(u64, Raw)>>,
}

static EVENTS: LazyLock<Events> = LazyLock::new(|| {
    let (send, receive) = unbounded();
    Events {
        send,
        receive: AsyncMutex::new(receive),
    }
});
/// The generation of the tray now shown: every event is stamped with it when the OS reports it,
/// and bumped when its tray drops or a new one shows, so events queued for a dead tray are
/// dropped by the next tray's pump instead of being delivered to its handler.
static GENERATION: AtomicU64 = AtomicU64::new(1);
static HANDLERS: Once = Once::new();
/// Whether a [`Tray`] exists.
static SHOWN: Mutex<bool> = Mutex::new(false);

/// The icon in the tray; dropping it removes it.
pub struct Tray {
    icon: TrayIcon,
    actions: Actions,
    _pump: Task<()>,
}

impl Drop for Tray {
    fn drop(&mut self) {
        *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = false;
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::Failed(error.to_string())
}

fn icon(image: &TrayImage) -> Result<Icon, Error> {
    Icon::from_rgba(image.rgba.clone(), image.width, image.height)
        .map_err(|error| Error::BadIcon(error.to_string()))
}

/// The actions by the id their rows have: the action's name.
type Actions = Rc<RefCell<HashMap<String, AppAction>>>;

fn menu(items: &[TrayMenuItem], actions: &Actions) -> Result<Menu, Error> {
    let menu = Menu::new();
    // Built aside and swapped in only on success: a failed append must not delete the live menu's actions.
    let mut built = HashMap::new();
    for row in items {
        match row {
            TrayMenuItem::Item { id, title, enabled } => {
                menu.append(&MenuItem::with_id(id.as_str(), title, *enabled, None))
            }
            TrayMenuItem::Action(action) => {
                let id = action.action.name().to_owned();
                let row = MenuItem::with_id(id.as_str(), action.title.as_str(), true, None);
                built.insert(id, action.clone());
                menu.append(&row)
            }
            TrayMenuItem::Separator => menu.append(&PredefinedMenuItem::separator()),
        }
        .map_err(failed)?;
    }
    *actions.borrow_mut() = built;
    Ok(menu)
}

/// Only a Mac has template images; elsewhere the flag is ignored.
#[cfg(target_os = "macos")]
fn with_icon(builder: TrayIconBuilder, icon: Icon, is_template: bool) -> TrayIconBuilder {
    match is_template {
        true => builder.with_icon_templated(icon),
        false => builder.with_icon(icon),
    }
}
#[cfg(not(target_os = "macos"))]
fn with_icon(builder: TrayIconBuilder, icon: Icon, _is_template: bool) -> TrayIconBuilder {
    builder.with_icon(icon)
}
#[cfg(target_os = "macos")]
fn set_icon(tray: &TrayIcon, icon: Option<Icon>, is_template: bool) -> tray_icon::Result<()> {
    match is_template {
        true => tray.set_icon_templated(icon),
        false => tray.set_icon(icon),
    }
}
#[cfg(not(target_os = "macos"))]
fn set_icon(tray: &TrayIcon, icon: Option<Icon>, _is_template: bool) -> tray_icon::Result<()> {
    tray.set_icon(icon)
}

/// tray-icon's button → ours. A table, so a new button is a row.
const BUTTONS: [(MouseButton, TrayButton); 3] = [
    (MouseButton::Left, TrayButton::Left),
    (MouseButton::Right, TrayButton::Right),
    (MouseButton::Middle, TrayButton::Middle),
];

fn button(from: MouseButton) -> TrayButton {
    BUTTONS
        .iter()
        .find(|(theirs, _)| *theirs == from)
        .map_or(TrayButton::Left, |(_, ours)| *ours)
}

/// `None` where the OS does not say (an empty rectangle).
fn bounds(rect: tray_icon::Rect) -> Option<IconBounds> {
    (rect.size.width > 0 && rect.size.height > 0).then_some(IconBounds {
        x: rect.position.x,
        y: rect.position.y,
        width: f64::from(rect.size.width),
        height: f64::from(rect.size.height),
    })
}

fn event(raw: Raw) -> Option<TrayEvent> {
    match raw {
        Raw::Menu(menu) => Some(TrayEvent::MenuItemChosen { id: menu.id.0 }),
        Raw::Tray(TrayIconEvent::Click {
            button: from,
            button_state: MouseButtonState::Up,
            rect,
            ..
        }) => Some(TrayEvent::Clicked {
            button: button(from),
            icon: bounds(rect),
        }),
        Raw::Tray(TrayIconEvent::DoubleClick {
            button: from, rect, ..
        }) => Some(TrayEvent::DoubleClicked {
            button: button(from),
            icon: bounds(rect),
        }),
        Raw::Tray(_) => None,
    }
}

impl Tray {
    pub(crate) fn show(
        config: TrayConfig,
        mut on_event: impl FnMut(TrayEvent, &mut App) + 'static,
        cx: &mut App,
    ) -> Result<Self, Error> {
        if *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) {
            return Err(Error::AlreadyShown);
        }
        HANDLERS.call_once(|| {
            TrayIconEvent::set_event_handler(Some(|tray| {
                EVENTS
                    .send
                    .unbounded_send((GENERATION.load(Ordering::Relaxed), Raw::Tray(tray)))
                    .ok();
            }));
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(|menu| {
                EVENTS
                    .send
                    .unbounded_send((GENERATION.load(Ordering::Relaxed), Raw::Menu(menu)))
                    .ok();
            })));
        });
        let actions = Actions::default();
        let image = icon(&config.image)?;
        let mut builder = TrayIconBuilder::new();
        builder = with_icon(builder, image, config.image.is_template);
        if let Some(tooltip) = &config.tooltip {
            builder = builder.with_tooltip(tooltip);
        }
        if !config.menu.is_empty() {
            builder = builder.with_menu(Box::new(menu(&config.menu, &actions)?));
        }
        let icon = builder.build().map_err(failed)?;
        *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = true;
        // fetch_add answers the old value; this tray owns the new one, which the OS callbacks stamp.
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        let pump_actions = actions.clone();
        let pump = cx.spawn(async move |cx| {
            let mut receiver = EVENTS.receive.lock().await;
            while let Some((sent, raw)) = receiver.next().await {
                if sent != generation {
                    continue;
                }
                let Some(event) = event(raw) else { continue };
                cx.update(|cx| match &event {
                    // An action's row goes the one way in, and runs.
                    TrayEvent::MenuItemChosen { id } if pump_actions.borrow().contains_key(id) => {
                        let action = pump_actions.borrow().get(id).cloned();
                        if let Some(action) = action {
                            deliver_app_opened(
                                cx,
                                AppOpened::new(OpenedBy::Tray).page(id.as_str()),
                            );
                            cx.dispatch_action(&*action.action);
                        }
                    }
                    _ => on_event(event, cx),
                });
            }
        });
        Ok(Tray {
            icon,
            actions,
            _pump: pump,
        })
    }

    /// Changes the icon.
    pub fn set_image(&self, image: &TrayImage) -> Result<(), Error> {
        let icon = Some(icon(image)?);
        set_icon(&self.icon, icon, image.is_template).map_err(failed)
    }

    /// Changes the hover text.
    pub fn set_tooltip(&self, tooltip: Option<&str>) -> Result<(), Error> {
        self.icon.set_tooltip(tooltip).map_err(failed)
    }

    /// Changes the menu. If the OS refuses a row the menu is left as it was (never deleted) and the refusal is
    /// logged; the live menu's actions stay as they were. (Returning it is 0.11's change: it would break 0.10.)
    pub fn set_menu(&self, items: &[TrayMenuItem]) {
        match menu(items, &self.actions) {
            Ok(menu) => self.icon.set_menu(Some(Box::new(menu) as _)),
            Err(error) => log::error!("tray-icon: the OS refused the new menu: {error}"),
        }
    }
}
