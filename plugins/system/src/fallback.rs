//! The parallax-widgets stand-ins, for the items whose route is `Fallback`: alerts and action sheets as `Dialog`s,
//! menus as `ContextMenu` / `DropdownMenu`, the date picker as `Calendar` + `TimeField`, the share sheet as a sheet
//! with Copy (and the portal's Email on Linux). Each answers through `pending::finish` with its token and owns a
//! `pending::Guard`, so a dialog the app closes (or a root replaced) cancels its presentation. Node ids
//! (`system-…`) are what the checks find (plugins/system/example/checks/expected.json).

use std::path::PathBuf;
use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, ClipboardItem, Context, ElementId, Entity, IntoElement, ParentElement, Pixels,
    Point, PromptButton, PromptHandle, PromptLevel, PromptResponse, RenderablePromptHandle, Role,
    SharedString, Window, div, fallback_prompt_renderer, prelude::*, px,
};
use parallax::gpui::{
    EventEmitter, FocusHandle, Focusable, Menu as AppMenu, MenuItem as AppMenuItem, Render,
};
use parallax::widgets::{
    Button, ButtonVariant, Calendar, CalendarState, ColorPicker, ColorPickerState, ContextMenu,
    DateBounds, Dialog, DropdownMenu, MenuBuilder, MenuItem, Modals, Picked, Placement, Root,
    RootPlugin, TimeField, TimeFieldState,
};

use crate::alert::{AlertButton, ButtonRole};
use crate::date::{DateMode, DatePick};
use crate::menu::{MenuItemId, NativeMenuItem, OnSelect, RowKind, Rows};
use crate::pending::{self, Answer, Guard, Outcome, Token};
use crate::{ColourPick, Error, Item, Route, Share, ShareOutcome, route};

pub(crate) fn init(cx: &mut App) {
    // GPUI's window.prompt asks the platform first only with its default builder, so the widgets' alert replaces
    // it only where the alert route is Fallback (no fork patch needed: the routes say where the OS has none).
    if route(Item::Alert) == Route::Fallback {
        cx.set_prompt_builder(prompt);
    }
    Root::register_plugin(cx, |_, _| MenuLayer { open: None });
}

/// An answer to a fallback, called once with the window it showed in.
type Answer1<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

/// A fallback dialog's footer button: answers, then closes the dialog.
fn footer_button(
    id: SharedString,
    label: SharedString,
    variant: ButtonVariant,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> Button {
    Button::new(ElementId::Name(id.clone()))
        .accessibility_id(id)
        .accessibility_label(label.clone())
        .variant(variant)
        .child(label)
        .on_click(move |_, window, cx| {
            on_click(window, cx);
            let _ = Modals::close(window, cx);
        })
}

/// How a choice is laid out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// A centred alert dialog, buttons in its footer; only a button (or Escape with a cancel button) closes it.
    Alert,
    /// A bottom sheet, one full-width row per action; Escape, back, a drag or a press outside dismiss it.
    Sheet,
}

/// Button role → its look. To restyle a role: change its row.
fn variant(role: ButtonRole) -> ButtonVariant {
    match role {
        ButtonRole::Default => ButtonVariant::Primary,
        ButtonRole::Cancel => ButtonVariant::Secondary,
        ButtonRole::Destructive => ButtonVariant::Danger,
    }
}

/// An alert or action sheet: `answer` gets the chosen index, or on dismissal the cancel button's (`None` without
/// one). Node ids: `system-alert` / `system-sheet`, buttons `…-<index>`.
pub(crate) fn choice(
    window: &mut Window,
    cx: &mut App,
    look: Look,
    title: Option<SharedString>,
    message: Option<SharedString>,
    buttons: Vec<AlertButton>,
    answer: impl Fn(Option<usize>, &mut Window, &mut App) + 'static,
) -> Result<(), Error> {
    let id = match look {
        Look::Alert => "system-alert",
        Look::Sheet => "system-sheet",
    };
    let cancel = buttons.iter().position(|b| b.role == ButtonRole::Cancel);
    let dismissible = look == Look::Sheet || cancel.is_some();
    // An alert with no button of its own has the dialog's OK.
    let dialogs_ok = buttons.is_empty();
    let buttons: Rc<[AlertButton]> = buttons.into();
    let answer: Answer1<Option<usize>> = Rc::new(answer);
    Modals::open(window, cx, move |dialog: Dialog, _, _| {
        let dialog = match look {
            Look::Alert => dialog.alert(),
            Look::Sheet => dialog.sheet(Placement::Bottom),
        };
        let on_close = answer.clone();
        let rows = buttons.iter().enumerate().map(|(index, button)| {
            let answer = answer.clone();
            let row = footer_button(
                format!("{id}-{index}").into(),
                button.label.clone(),
                variant(button.role),
                move |window, cx| answer(Some(index), window, cx),
            );
            match look {
                Look::Alert => row,
                Look::Sheet => row.w_full(),
            }
        });
        let dialog = title.clone().into_iter().fold(dialog, Dialog::title);
        let dialog = message
            .clone()
            .into_iter()
            .fold(dialog, Dialog::description);
        let dialog = dialog
            .accessibility_id(id)
            .close_on_escape(dismissible)
            // Else only the buttons answer Enter: a focused button clicks.
            .on_ok(move |_, _| dialogs_ok)
            .on_cancel(move |_, _| dismissible)
            .on_close(move |_, window, cx| on_close(cancel, window, cx));
        match look {
            Look::Alert => rows.fold(dialog, Dialog::footer),
            Look::Sheet => dialog.child(div().flex().flex_col().gap_2().children(rows)),
        }
    })
    .map_err(|_| Error::NoWindow)
}

/// The empty view GPUI's prompt machinery owns while the widgets' alert shows: it emits the answer.
struct PromptBridge {
    focus: FocusHandle,
}

impl EventEmitter<PromptResponse> for PromptBridge {}

impl Focusable for PromptBridge {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for PromptBridge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// GPUI's prompt builder where the alert route is Fallback: `window.prompt` shows the widgets' alert dialog. A
/// window whose root is not a widgets `Root` gets GPUI's own fallback prompt.
fn prompt(
    level: PromptLevel,
    message: &str,
    detail: Option<&str>,
    actions: &[PromptButton],
    handle: PromptHandle,
    window: &mut Window,
    cx: &mut App,
) -> RenderablePromptHandle {
    if Root::read(window, cx).is_err() {
        return fallback_prompt_renderer(level, message, detail, actions, handle, window, cx);
    }
    let bridge = cx.new(|cx| PromptBridge {
        focus: cx.focus_handle(),
    });
    // The bridge takes focus first, so the dialog's focus returns to it and GPUI's then to the app's.
    let renderable = handle.with_view(bridge.clone(), window, cx);
    // The answer when no button was chosen (the dialog failed to open, or closed with none): the cancel button's
    // index as on every OS's alert, else the last button's (GPUI's prompts list the dismissing one last). GPUI's
    // prompt has no "no answer", and an unanswered bridge hangs `window.prompt` for good.
    let unanswered = actions
        .iter()
        .position(PromptButton::is_cancel)
        .unwrap_or(actions.len().saturating_sub(1));
    let buttons = actions
        .iter()
        .map(|action| match action {
            PromptButton::Cancel(label) => AlertButton::cancel(label.clone()),
            PromptButton::Ok(label) | PromptButton::Other(label) => AlertButton::new(label.clone()),
        })
        .collect();
    let opened = choice(
        window,
        cx,
        Look::Alert,
        Some(SharedString::from(message.to_string())),
        detail.map(|detail| SharedString::from(detail.to_string())),
        buttons,
        {
            let bridge = bridge.clone();
            move |chosen, _, cx| {
                let index = chosen.unwrap_or(unanswered);
                bridge.update(cx, |_, cx| cx.emit(PromptResponse(index)));
            }
        },
    );
    if let Err(error) = opened {
        log::error!("system: the prompt's dialog did not open: {error}");
        // Emitted after this update, once GPUI holds the prompt, so its subscription can take it down.
        bridge.update(cx, |_, cx| cx.emit(PromptResponse(unanswered)));
    }
    renderable
}

/// The widgets menu rows for `items`; choosing one calls `select` with its id. Ids: `system-menu-<id>`.
fn menu_rows(items: &[NativeMenuItem], select: &Answer1<MenuItemId>) -> Vec<MenuItem> {
    items
        .iter()
        .map(|item| match &item.kind {
            RowKind::Choice {
                id,
                enabled,
                checked,
                destructive,
            } => {
                let row = match checked {
                    Some(checked) => MenuItem::checkbox(item.label.clone(), *checked),
                    None => MenuItem::new(item.label.clone()),
                };
                let (select, id) = (select.clone(), id.clone());
                let row = row
                    .disabled(!enabled)
                    .accessibility_id(format!("system-menu-{}", id.as_str()))
                    .on_select(move |window, cx| select(id.clone(), window, cx));
                match destructive {
                    true => row.danger(),
                    false => row,
                }
            }
            RowKind::Separator => MenuItem::separator(),
            RowKind::Submenu(items) => {
                MenuItem::submenu(item.label.clone(), menu_rows(items, select))
            }
        })
        .collect()
}

/// An open popup menu: its presentation (replaced or dropped with the window's root, it is cancelled), where it
/// opened, its rows.
struct OpenMenu {
    guard: Guard,
    at: Point<Pixels>,
    items: Vec<NativeMenuItem>,
}

/// The overlay popup menus open in (a widgets `RootPlugin`, one per window): a controlled `ContextMenu` on a 1×1
/// box at the point, as Android's PopupMenu opens on a 1×1 anchor view and GPUI Kit's native_menu fallback opens
/// the component menu at the point.
pub(crate) struct MenuLayer {
    open: Option<OpenMenu>,
}

impl RootPlugin for MenuLayer {
    fn has_open_layers(&self, _: &App) -> bool {
        self.open.is_some()
    }
}

impl Render for MenuLayer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(open) = &self.open else {
            return div();
        };
        let token = open.guard.token();
        let layer = cx.entity().downgrade();
        let close = move |cx: &mut App| {
            let _ = layer.update(cx, |layer, cx| {
                layer.open = None;
                cx.notify();
            });
        };
        let chosen = close.clone();
        let select: Answer1<MenuItemId> = Rc::new(move |id, _, cx| {
            pending::finish(token, Outcome::Done(Answer::MenuItem(id)));
            chosen(cx);
        });
        div().absolute().left(open.at.x).top(open.at.y).child(
            ContextMenu::new("system-menu")
                .accessibility_id("system-menu")
                .accessibility_label("Menu")
                .open(true)
                .items(menu_rows(&open.items, &select))
                // Closed without a choice (a choice answered first: this token is then stale).
                .on_open_change(move |open, _, cx| {
                    if !open {
                        pending::finish(token, Outcome::Cancelled);
                        close(cx);
                    }
                })
                .child(div().size(px(1.))),
        )
    }
}

/// Opens the popup menu fallback at `at` in `window`'s menu layer.
pub(crate) fn open_menu(
    window: &mut Window,
    cx: &mut App,
    token: Token,
    at: Point<Pixels>,
    items: Vec<NativeMenuItem>,
) -> Result<(), Error> {
    let layer = Root::read(window, cx)
        .ok()
        .and_then(|root| root.plugin::<MenuLayer>())
        .ok_or(Error::NoWindow)?;
    layer.update(cx, |layer, cx| {
        layer.open = Some(OpenMenu {
            guard: Guard::new(token),
            at,
            items,
        });
        cx.notify();
    });
    Ok(())
}

/// An element's context menu as a widgets `ContextMenu` (right click, long press, Shift+F10, the Menu key).
pub(crate) fn context_menu(
    id: SharedString,
    child: AnyElement,
    items: Rows,
    on_select: OnSelect,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let select: Answer1<MenuItemId> = Rc::new(move |id, window, cx| on_select(&id, window, cx));
    let rows = menu_rows(&items(window, cx), &select);
    ContextMenu::new(ElementId::Name(id.clone()))
        .accessibility_id(id)
        .items(rows)
        .child(child)
        .into_any_element()
}

/// The in-window menu bar (Radix's Menubar): a `MenuBar` row of dropdown menus. Ids: `system-menubar`, its
/// menus `system-menubar-<index>`.
pub(crate) fn menu_bar(menus: &[AppMenu]) -> AnyElement {
    let menus = menus.iter().enumerate().map(|(index, menu)| {
        let id: SharedString = format!("system-menubar-{index}").into();
        DropdownMenu::new(ElementId::Name(id.clone()))
            .accessibility_label(menu.name.clone())
            .accessibility_id(format!("{id}-menu"))
            .trigger(
                Button::new(ElementId::Name(format!("{id}-button").into()))
                    .accessibility_id(id.clone())
                    .accessibility_label(menu.name.clone())
                    .variant(ButtonVariant::Ghost)
                    .disabled(menu.disabled)
                    .child(menu.name.clone()),
            )
            .items(bar_rows(&id, &menu.items))
    });
    div()
        .id("system-menubar")
        .accessibility_id("system-menubar")
        .role(Role::MenuBar)
        .aria_label("Menu bar")
        .flex()
        .flex_row()
        .children(menus)
        .into_any_element()
}

/// GPUI menu items as widgets rows: an action row dispatches its action where focus returns. Row ids:
/// `<id>-<index>`, nested per submenu.
fn bar_rows(id: &str, items: &[AppMenuItem]) -> Vec<MenuItem> {
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            AppMenuItem::Separator => Some(MenuItem::separator()),
            AppMenuItem::Submenu(menu) => Some(MenuItem::submenu(
                menu.name.clone(),
                bar_rows(&format!("{id}-{index}"), &menu.items),
            )),
            // The OS fills a system menu (macOS's Services); there is none to draw in a window.
            AppMenuItem::SystemMenu(_) => None,
            AppMenuItem::Action {
                name,
                action,
                checked,
                disabled,
                ..
            } => {
                let row = match checked {
                    true => MenuItem::checkbox(name.clone(), true),
                    false => MenuItem::new(name.clone()),
                };
                Some(
                    row.action(action.boxed_clone())
                        .disabled(*disabled)
                        .accessibility_id(format!("{id}-{index}")),
                )
            }
        })
        .collect()
}

/// What one step of the date picker shows.
enum Step {
    Days(Entity<CalendarState>),
    Time(Entity<TimeFieldState>),
}

/// The date picker: a `Calendar` (Date) or a `TimeField` (Time) in a dialog with Cancel and Done; DateTime is the
/// day, then the time, as Android chains its two dialogs (one widget per dialog: GPUI's accessibility tree takes
/// one active descendant per frame, and the calendar and the time field each claim one). Ids: `system-date`,
/// `system-date-calendar`, `system-date-time`, `system-date-done`, `system-date-cancel`.
pub(crate) fn date(
    window: &mut Window,
    cx: &mut App,
    guard: Rc<Guard>,
    pick: DatePick,
) -> Result<(), Error> {
    let token = guard.token();
    let initial = pick.initial;
    // (title, the mode a Done moves on to)
    let (title, then) = match pick.mode {
        DateMode::Date => ("Pick a date", None),
        DateMode::Time => ("Pick a time", None),
        DateMode::DateTime => ("Pick a date", Some(DateMode::Time)),
    };
    let step = match pick.mode {
        DateMode::Date | DateMode::DateTime => Step::Days(cx.new(|cx| {
            let bounds = DateBounds::new(pick.min.map(|m| m.date()), pick.max.map(|m| m.date()));
            let mut state = CalendarState::new(window, cx).bounds(bounds);
            state.set_date(Picked::Single(Some(initial.date())), window, cx);
            state
        })),
        DateMode::Time => Step::Time(cx.new(|cx| {
            let mut state = TimeFieldState::new(window, cx);
            state.set_time(initial.time(), window, cx);
            state
        })),
    };
    let step = Rc::new(step);
    Modals::open(window, cx, move |dialog: Dialog, _, _| {
        // The dialog owns the presentation: closed by the app (`Modals::close_all`), it is cancelled; a DateTime's
        // time step takes it over from the day step.
        let chain = guard.clone();
        let body = match step.as_ref() {
            Step::Days(days) => Calendar::new("system-date-calendar", days)
                .accessibility_id("system-date-calendar")
                .into_any_element(),
            Step::Time(time) => TimeField::new("system-date-time", time)
                .label("Time")
                .accessibility_id("system-date-time")
                .into_any_element(),
        };
        let (step, pick) = (step.clone(), pick.clone());
        let done = move |window: &mut Window, cx: &mut App| {
            let picked = match step.as_ref() {
                Step::Days(days) => match days.read(cx).date() {
                    Picked::Single(Some(day)) => DateMode::Date.merge(initial, day.at(0, 0, 0, 0)),
                    _ => initial,
                },
                Step::Time(time) => DateMode::Time
                    .merge(initial, initial.date().to_datetime(time.read(cx).time(cx))),
            };
            match then {
                None => pending::finish(token, Outcome::Done(Answer::Date(picked))),
                // After this dialog has closed (the button closes it once this returns).
                Some(mode) => {
                    let next = DatePick {
                        mode,
                        initial: picked,
                        ..pick.clone()
                    };
                    let chain = chain.clone();
                    window.defer(cx, move |window, cx| {
                        if let Err(error) = date(window, cx, chain.clone(), next) {
                            chain.finish(Outcome::Failed(error));
                        }
                    });
                }
            }
        };
        dialog
            .accessibility_id("system-date")
            .title(title)
            .child(body)
            .on_close(move |_, _, _| pending::finish(token, Outcome::Cancelled))
            .footer(footer_button(
                "system-date-cancel".into(),
                "Cancel".into(),
                ButtonVariant::Secondary,
                move |_, _| pending::finish(token, Outcome::Cancelled),
            ))
            .footer(footer_button(
                "system-date-done".into(),
                "Done".into(),
                ButtonVariant::Primary,
                done,
            ))
    })
    .map_err(|_| Error::NoWindow)
}

/// The share sheet: Copy (text and link to the clipboard), on Linux Email (the desktop portal, files attached),
/// Cancel. Ids: `system-share`, `system-share-copy`, `system-share-email`, `system-share-cancel`.
pub(crate) fn share(
    window: &mut Window,
    cx: &mut App,
    token: Token,
    share: Share,
) -> Result<(), Error> {
    let body = share.body();
    let files = share.files;
    let guard = Rc::new(Guard::new(token));
    Modals::open(window, cx, move |dialog: Dialog, _, _| {
        // The sheet owns the presentation: closed by the app, it is cancelled (the Email row keeps it while the
        // portal answers).
        let _owner = &guard;
        let copy = (!body.is_empty()).then(|| {
            let body = body.clone();
            footer_button(
                "system-share-copy".into(),
                "Copy".into(),
                ButtonVariant::Primary,
                move |_, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(body.clone()));
                    pending::finish(token, Outcome::Done(Answer::Share(ShareOutcome::Copied)));
                },
            )
        });
        let summary = files_summary(&files);
        dialog
            .sheet(Placement::Bottom)
            .title("Share")
            .accessibility_id("system-share")
            .children((!body.is_empty()).then(|| div().child(body.clone())))
            .children(summary.map(|summary| div().child(summary)))
            .on_close(move |_, _, _| pending::finish(token, Outcome::Cancelled))
            .children(copy)
            .children(email_row(&guard, &body, &files))
            .footer(footer_button(
                "system-share-cancel".into(),
                "Cancel".into(),
                ButtonVariant::Secondary,
                move |_, _| pending::finish(token, Outcome::Cancelled),
            ))
    })
    .map_err(|_| Error::NoWindow)
}

fn files_summary(files: &[PathBuf]) -> Option<String> {
    match files.len() {
        0 => None,
        1 => Some("1 file".into()),
        n => Some(format!("{n} files")),
    }
}

/// Linux's Email row: the desktop portal's Email request with the body and the files attached.
#[cfg(target_os = "linux")]
fn email_row(guard: &Rc<Guard>, body: &str, files: &[PathBuf]) -> Option<Button> {
    let (body, files, guard) = (body.to_string(), files.to_vec(), guard.clone());
    Some(footer_button(
        "system-share-email".into(),
        "Email".into(),
        ButtonVariant::Secondary,
        move |_, cx| {
            let (body, files, guard) = (body.clone(), files.clone(), guard.clone());
            cx.spawn(async move |_| {
                let outcome = match email(body, files).await {
                    Ok(()) => Outcome::Done(Answer::Share(ShareOutcome::Shared {
                        target: Some("email".into()),
                    })),
                    Err(error) => Outcome::Failed(error),
                };
                guard.finish(outcome);
            })
            .detach();
        },
    ))
}

#[cfg(not(target_os = "linux"))]
fn email_row(_: &Rc<Guard>, _: &str, _: &[PathBuf]) -> Option<Button> {
    None
}

#[cfg(target_os = "linux")]
async fn email(body: String, files: Vec<PathBuf>) -> Result<(), Error> {
    let mut request = ashpd::desktop::email::EmailRequest::default().body(body.as_str());
    for path in files {
        let file = std::fs::File::open(&path)
            .map_err(|e| Error::Os(format!("{}: {e}", path.display())))?;
        request = request.attach(file.into());
    }
    let unavailable = |e: ashpd::Error| Error::Unavailable {
        reason: e.to_string(),
    };
    request
        .send()
        .await
        .map_err(unavailable)?
        .response()
        .map_err(unavailable)
}

/// The colour picker: parallax-widgets' `ColorPicker` (inline) in a dialog with Cancel and Done. Ids:
/// `system-colour`, the picker's `system-colour-picker-…` nodes, `system-colour-done`, `-cancel`.
pub(crate) fn colour(
    window: &mut Window,
    cx: &mut App,
    token: Token,
    pick: ColourPick,
) -> Result<(), Error> {
    let state =
        cx.new(|cx| ColorPickerState::new("system-colour-picker", cx).default_value(pick.initial));
    let guard = Guard::new(token);
    Modals::open(window, cx, move |dialog: Dialog, _, _| {
        // The dialog owns the presentation: closed by the app, it is cancelled.
        let _owner = &guard;
        let chosen = state.clone();
        dialog
            .accessibility_id("system-colour")
            .title("Pick a colour")
            .child(
                ColorPicker::new(&state)
                    .alpha(pick.alpha)
                    .accessibility_label("Colour"),
            )
            .on_close(move |_, _, _| pending::finish(token, Outcome::Cancelled))
            .footer(footer_button(
                "system-colour-cancel".into(),
                "Cancel".into(),
                ButtonVariant::Secondary,
                move |_, _| pending::finish(token, Outcome::Cancelled),
            ))
            .footer(footer_button(
                "system-colour-done".into(),
                "Done".into(),
                ButtonVariant::Primary,
                move |_, cx| {
                    let colour = chosen.read(cx).value();
                    pending::finish(token, Outcome::Done(Answer::Colour(colour)));
                },
            ))
    })
    .map_err(|_| Error::NoWindow)
}
