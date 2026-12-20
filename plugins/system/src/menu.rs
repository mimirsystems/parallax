//! Menus: a popup menu at a point, an element's context menu, and the app's menu bar.

use std::rc::Rc;

use parallax::gpui::{
    AnyElement, App, Global, HitboxBehavior, IntoElement, LongPressEvent, Menu, MenuItem,
    MouseButton, OwnedMenu, OwnedMenuItem, ParentElement, Pixels, Point, RenderOnce, SharedString,
    StyleRefinement, Task, TouchPhase, Window, canvas, div, prelude::*,
};
use parallax::widgets::{NativeOverlayRow, set_native_overlay_presenter};

use crate::pending::{self, Answer};
use crate::route::{Drawn, require};
use crate::{Error, Item, Route, fallback, native, route};

/// Names a menu row: what [`popup_menu`] answers and a context menu's `on_select` gets.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MenuItemId(SharedString);

impl MenuItemId {
    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<T: Into<SharedString>> From<T> for MenuItemId {
    fn from(id: T) -> Self {
        Self(id.into())
    }
}

/// What a row is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RowKind {
    Choice {
        id: MenuItemId,
        enabled: bool,
        checked: Option<bool>,
        destructive: bool,
    },
    Separator,
    Submenu(Vec<NativeMenuItem>),
}

/// One row of a popup or context menu.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeMenuItem {
    pub(crate) label: SharedString,
    pub(crate) kind: RowKind,
}

impl NativeMenuItem {
    /// A row the person can choose; choosing it answers `id`.
    pub fn new(id: impl Into<MenuItemId>, label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            kind: RowKind::Choice {
                id: id.into(),
                enabled: true,
                checked: None,
                destructive: false,
            },
        }
    }

    /// A line between groups of rows.
    pub fn separator() -> Self {
        Self {
            label: SharedString::default(),
            kind: RowKind::Separator,
        }
    }

    /// A row opening a submenu of `items`.
    pub fn submenu(label: impl Into<SharedString>, items: Vec<NativeMenuItem>) -> Self {
        Self {
            label: label.into(),
            kind: RowKind::Submenu(items),
        }
    }

    /// Greys the row out; it cannot be chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let RowKind::Choice { enabled, .. } = &mut self.kind {
            *enabled = !disabled;
        }
        self
    }

    /// Shows a check mark (`true`) or room for one (`false`).
    pub fn checked(mut self, value: bool) -> Self {
        if let RowKind::Choice { checked, .. } = &mut self.kind {
            *checked = Some(value);
        }
        self
    }

    /// Marks the row as deleting or discarding (red where the OS has a destructive style).
    pub fn destructive(mut self) -> Self {
        if let RowKind::Choice { destructive, .. } = &mut self.kind {
            *destructive = true;
        }
        self
    }
}

/// Shows a menu of `items` at `position` (window coordinates). Answers the chosen row's id, or `None` when the
/// person dismissed it. A menu with no rows (nothing, or only separators) answers `None` without showing.
pub fn popup_menu(
    window: &mut Window,
    cx: &mut App,
    position: Point<Pixels>,
    items: Vec<NativeMenuItem>,
) -> Task<Result<Option<MenuItemId>, Error>> {
    // A menu with no rows never opens (widgets' `ContextMenu`, Android's PopupMenu, UIKit's edit menu), so it would
    // never answer either.
    if !shows_rows(&items) {
        return Task::ready(Ok(None));
    }
    pending::present(
        window,
        cx,
        Item::PopupMenu,
        move |drawn, token, window, cx| match drawn {
            Drawn::Native => native::popup_menu(token, window, cx, (position, items)),
            Drawn::Fallback => fallback::open_menu(window, cx, token, position, items),
        },
        |answer| match answer {
            Answer::MenuItem(id) => Some(Some(id)),
            _ => None,
        },
        None,
    )
}

/// Whether a menu level has a row to show: anything but separators (widgets' `has_rows`).
fn shows_rows(items: &[NativeMenuItem]) -> bool {
    items.iter().any(|item| item.kind != RowKind::Separator)
}

/// One OS menu row as the macOS and Windows shells build it. `command` is what choosing it answers, an index whose
/// meaning the caller gives (into the plan's ids, an action sheet's actions, the menu bar's actions); a row without
/// one cannot be chosen.
#[cfg_attr(not(any(target_os = "macos", windows, test)), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Row {
    Separator,
    Choice {
        title: SharedString,
        enabled: bool,
        /// A check mark.
        checked: bool,
        command: Option<usize>,
    },
    Submenu {
        title: SharedString,
        enabled: bool,
        rows: Vec<Row>,
    },
}

/// GPUI Kit's `build_menu` rule: each enabled row's command is its index in `ids`, so the chosen command maps back
/// to its id; a disabled row gets none. Submenus share `ids`. Neither NSMenu nor Win32 menus have a destructive
/// style (RN-macos's note), so a destructive row looks like any other.
#[cfg_attr(not(any(target_os = "macos", windows, test)), allow(dead_code))]
pub(crate) fn plan(items: &[NativeMenuItem], ids: &mut Vec<MenuItemId>) -> Vec<Row> {
    items
        .iter()
        .map(|item| match &item.kind {
            RowKind::Separator => Row::Separator,
            RowKind::Submenu(items) => Row::Submenu {
                title: item.label.clone(),
                enabled: true,
                rows: plan(items, ids),
            },
            RowKind::Choice {
                id,
                enabled,
                checked,
                destructive: _,
            } => Row::Choice {
                title: item.label.clone(),
                enabled: *enabled,
                checked: *checked == Some(true),
                command: enabled.then(|| {
                    ids.push(id.clone());
                    ids.len() - 1
                }),
            },
        })
        .collect()
}

/// How a target's react-native-menu port shows separators and submenus. To add a target's rule: a variant and its
/// arms in `rn_level`.
#[cfg_attr(
    not(any(target_os = "ios", target_os = "android", test)),
    allow(dead_code)
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grouping {
    /// iOS (RCTMenuItem.swift): separators split a level into inline groups (`displayInline`), as UIKit draws a
    /// line between them; submenus nest without limit.
    #[cfg_attr(not(any(target_os = "ios", test)), allow(dead_code))]
    InlineGroups,
    /// Android (MenuView.java): a separator is a `{"separator": true}` row, and one level of submenus nests (a
    /// submenu's own separators and submenus are left out).
    #[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
    SeparatorRows,
}

/// Rows as react-native-menu's action dictionaries (its JavaScript `MenuAction`: `id`, `title`, `attributes`,
/// `state`, `subactions`, `displayInline`), which its iOS `RCTMenuAction` and its Android MenuView read.
#[cfg_attr(
    not(any(target_os = "ios", target_os = "android", test)),
    allow(dead_code)
)]
pub(crate) fn rn_menu_actions(items: &[NativeMenuItem], grouping: Grouping) -> serde_json::Value {
    rn_level(items, grouping, true)
}

#[cfg_attr(
    not(any(target_os = "ios", target_os = "android", test)),
    allow(dead_code)
)]
fn rn_level(items: &[NativeMenuItem], grouping: Grouping, top: bool) -> serde_json::Value {
    use serde_json::json;
    let action = |item: &NativeMenuItem| match &item.kind {
        RowKind::Choice {
            id,
            enabled,
            checked,
            destructive,
        } => {
            let mut action = json!({
                "id": id.as_str(),
                "title": item.label.as_ref(),
                "attributes": { "disabled": !enabled, "destructive": destructive },
            });
            if let Some(on) = checked {
                action["state"] = json!(if *on { "on" } else { "off" });
            }
            Some(action)
        }
        // An empty submenu has nothing to choose: left out (UIKit would answer a made-up id for it).
        RowKind::Submenu(children) if !shows_rows(children) => None,
        RowKind::Submenu(children) => match (grouping, top) {
            (Grouping::InlineGroups, _) | (Grouping::SeparatorRows, true) => Some(json!({
                "title": item.label.as_ref(),
                "subactions": rn_level(children, grouping, false),
            })),
            (Grouping::SeparatorRows, false) => None,
        },
        RowKind::Separator => match (grouping, top) {
            (Grouping::SeparatorRows, true) => Some(json!({"separator": true})),
            (Grouping::SeparatorRows, false) | (Grouping::InlineGroups, _) => None,
        },
    };
    let separated = items.iter().any(|item| item.kind == RowKind::Separator);
    match (grouping, separated) {
        (Grouping::InlineGroups, true) => items
            .split(|item| item.kind == RowKind::Separator)
            .filter(|group| shows_rows(group))
            .map(|group| {
                json!({
                    "title": "",
                    "displayInline": true,
                    "subactions": group.iter().filter_map(action).collect::<Vec<_>>(),
                })
            })
            .collect(),
        (Grouping::InlineGroups, false) | (Grouping::SeparatorRows, _) => {
            items.iter().filter_map(action).collect()
        }
    }
}

pub(crate) type Rows = Rc<dyn Fn(&mut Window, &mut App) -> Vec<NativeMenuItem>>;
pub(crate) type OnSelect = Rc<dyn Fn(&MenuItemId, &mut Window, &mut App)>;

/// Gives any element a context menu.
pub trait NativeContextMenuExt: IntoElement + Sized {
    /// Opens a menu of `items` (built when it opens) on the platform's context-menu gesture over this element:
    /// a right click, a long press, Shift+F10 or the Menu key in the fallback. `on_select` gets the chosen row's id.
    fn native_context_menu(
        self,
        id: impl Into<SharedString>,
        items: impl Fn(&mut Window, &mut App) -> Vec<NativeMenuItem> + 'static,
        on_select: impl Fn(&MenuItemId, &mut Window, &mut App) + 'static,
    ) -> NativeContextMenu {
        NativeContextMenu {
            id: id.into(),
            child: self.into_any_element(),
            items: Rc::new(items),
            on_select: Rc::new(on_select),
            style: StyleRefinement::default(),
        }
    }
}

impl<E: IntoElement> NativeContextMenuExt for E {}

/// An element with a context menu ([`NativeContextMenuExt::native_context_menu`]).
///
/// Its `Styled` calls size and place the box the element sits in (`.flex_1()`, `.size_full()`, a margin), so a
/// flex-sized element keeps its size inside the menu's wrapper.
#[derive(IntoElement)]
pub struct NativeContextMenu {
    pub(crate) id: SharedString,
    pub(crate) child: AnyElement,
    pub(crate) items: Rows,
    pub(crate) on_select: OnSelect,
    style: StyleRefinement,
}

impl Styled for NativeContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for NativeContextMenu {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = std::mem::take(&mut self.style);
        let inner = match route(Item::ContextMenu) {
            Route::Native => native::context_menu(self),
            Route::Fallback => {
                fallback::context_menu(self.id, self.child, self.items, self.on_select, window, cx)
            }
            Route::Unsupported => self.child,
        };
        // One outer box on every route, so the app's size reaches the element whichever menu is under it.
        let mut outer = div();
        outer.style().refine(&style);
        outer.child(inner)
    }
}

/// The native context menu where the OS has a menu at a point but no context-menu gesture of its own (macOS,
/// Windows, Android): `popup_menu` at the press, a right click, or GPUI's long press claimed as parallax-widgets'
/// ContextMenu claims it (its hitbox's listener goes in before the children's, so an inner context menu or text
/// field claims first). Android shows its PopupMenu there (react-native-menu opens on a long press).
#[cfg_attr(
    not(any(target_os = "macos", windows, target_os = "android")),
    allow(dead_code)
)]
pub(crate) fn at_press(menu: NativeContextMenu) -> AnyElement {
    let open = {
        let (items, on_select) = (menu.items, menu.on_select);
        Rc::new(
            move |at: Point<Pixels>, window: &mut Window, cx: &mut App| {
                let rows = items(window, cx);
                let chosen = popup_menu(window, cx, at, rows);
                let on_select = on_select.clone();
                let handle = window.window_handle();
                cx.spawn(async move |cx| {
                    if let Ok(Some(id)) = chosen.await {
                        let _ = handle.update(cx, |_, window, cx| on_select(&id, window, cx));
                    }
                })
                .detach();
            },
        )
    };
    let touch = open.clone();
    div()
        .id(menu.id)
        .relative()
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                        // Hovered, not just inside: a dialog covering the element has the press.
                        if phase.bubble()
                            && event.phase == TouchPhase::Started
                            && hitbox.is_hovered(window)
                            && !window.default_prevented()
                        {
                            window.prevent_default();
                            touch(event.position, window, cx);
                        }
                    });
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(menu.child)
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            open(event.position, window, cx)
        })
        .into_any_element()
}

/// The app's menus as last set, for the menu bar; `generation` counts the sets, so a window's OS menu bar is
/// rebuilt only when they change.
pub(crate) struct AppMenus {
    pub(crate) menus: Vec<OwnedMenu>,
    pub(crate) generation: u64,
}

impl Global for AppMenus {}

/// Sets the app's menu bar: the OS's on macOS (upstream GPUI) and, through [`AppMenuBar`], on Windows (an `HMENU` on
/// each window that places it), and [`AppMenuBar`]'s rows where the route is `Fallback`. Call it again to change
/// the menus.
pub fn set_app_menus(cx: &mut App, menus: Vec<Menu>) {
    let owned: Vec<OwnedMenu> = menus.into_iter().map(Menu::owned).collect();
    cx.set_menus(owned.iter().map(to_menu));
    let generation = cx
        .try_global::<AppMenus>()
        .map_or(0, |menus| menus.generation + 1);
    cx.set_global(AppMenus {
        menus: owned,
        generation,
    });
    cx.refresh_windows();
}

/// GPUI takes menus by value and keeps owned copies; this rebuilds one from a copy.
fn to_menu(menu: &OwnedMenu) -> Menu {
    Menu::new(menu.name.clone())
        .disabled(menu.disabled)
        .items(menu.items.iter().map(|item| match item {
            OwnedMenuItem::Separator => MenuItem::Separator,
            OwnedMenuItem::Submenu(submenu) => MenuItem::Submenu(to_menu(submenu)),
            OwnedMenuItem::SystemMenu(os) => MenuItem::os_submenu(os.name.clone(), os.menu_type),
            OwnedMenuItem::Action {
                name,
                action,
                os_action,
                checked,
                disabled,
            } => MenuItem::Action {
                name: name.clone().into(),
                action: action.boxed_clone(),
                os_action: *os_action,
                checked: *checked,
                disabled: *disabled,
            },
        }))
}

/// The app's menu bar inside the window, where the OS has none for it (the `AppMenus` route is `Fallback`): a row
/// of menu buttons from [`set_app_menus`] (Radix's Menubar). On Windows it puts the OS menu bar on its window
/// instead (a window with its own title bar gets the row); elsewhere it draws nothing, so an app can place it
/// unconditionally above its content.
#[derive(IntoElement, Default)]
pub struct AppMenuBar;

impl AppMenuBar {
    /// The menu bar.
    pub fn new() -> Self {
        Self
    }
}

impl RenderOnce for AppMenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match (require(Item::AppMenus, window), cx.try_global::<AppMenus>()) {
            (Ok(Drawn::Fallback), Some(menus)) => fallback::menu_bar(&menus.menus),
            // macOS's bar is upstream GPUI's; Windows' goes on this window.
            #[cfg(windows)]
            (Ok(Drawn::Native), Some(_)) => {
                if let Err(error) = crate::win32::menu_bar(window, cx) {
                    log::error!("system: the Windows menu bar: {error}");
                }
                div().into_any_element()
            }
            (Ok(Drawn::Native), _) | (Ok(Drawn::Fallback), None) | (Err(_), _) => {
                div().into_any_element()
            }
        }
    }
}

/// Fills parallax-widgets' native overlay hook with [`popup_menu`] where the OS draws popup menus: a select's or
/// dropdown menu's `Native` presentation then opens the OS menu under its trigger (docs/widgets-adaptive.md).
/// Elsewhere the hook stays empty, and those widgets show their sheet.
pub(crate) fn install_overlay_presenter(cx: &mut App) {
    if route(Item::PopupMenu) != Route::Native {
        return;
    }
    set_native_overlay_presenter(cx, |overlay, answer, window, cx| {
        let items = overlay_items(&overlay.rows, "");
        let chosen = popup_menu(window, cx, overlay.anchor.bottom_left(), items);
        window
            .spawn(cx, async move |cx| {
                // The row's id is its path, "2" or "3/0" (`overlay_items`).
                let path = chosen.await.ok().flatten().and_then(|id| {
                    id.as_str()
                        .split('/')
                        .map(|index| index.parse().ok())
                        .collect::<Option<Vec<usize>>>()
                });
                cx.update(|window, cx| answer(path, window, cx)).ok();
            })
            .detach();
    });
}

/// The widgets' rows as menu rows, each choice's id its path from the top (`prefix` names the submenu's).
fn overlay_items(rows: &[NativeOverlayRow], prefix: &str) -> Vec<NativeMenuItem> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            let path = format!("{prefix}{index}");
            match row {
                NativeOverlayRow::Choice {
                    label,
                    disabled,
                    checked,
                    destructive,
                    ..
                } => {
                    let item = NativeMenuItem::new(path, label.clone()).disabled(*disabled);
                    let item = match checked {
                        Some(checked) => item.checked(*checked),
                        None => item,
                    };
                    match destructive {
                        true => item.destructive(),
                        false => item,
                    }
                }
                NativeOverlayRow::Separator => NativeMenuItem::separator(),
                NativeOverlayRow::Submenu { label, rows } => {
                    NativeMenuItem::submenu(label.clone(), overlay_items(rows, &format!("{path}/")))
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Rows as react-native-menu's `MenuAction`s (its src/types.ts), what RCTMenuItem.swift and MenuView.java read.
    #[test]
    fn rn_menu_action_rows() {
        use Grouping::{InlineGroups, SeparatorRows};
        let off = json!({"disabled": false, "destructive": false});
        let nested = || {
            vec![
                NativeMenuItem::new("copy", "Copy"),
                NativeMenuItem::separator(),
                NativeMenuItem::submenu(
                    "Share",
                    vec![
                        NativeMenuItem::new("mail", "Mail"),
                        NativeMenuItem::separator(),
                        NativeMenuItem::submenu("More", vec![NativeMenuItem::new("x", "X")]),
                    ],
                ),
            ]
        };
        // (name, grouping, rows, actions)
        let rows = [
            (
                "a plain row",
                InlineGroups,
                vec![NativeMenuItem::new("copy", "Copy")],
                json!([{"id": "copy", "title": "Copy", "attributes": off}]),
            ),
            (
                "checked, disabled and destructive",
                SeparatorRows,
                vec![
                    NativeMenuItem::new("wrap", "Wrap").checked(true),
                    NativeMenuItem::new("ruler", "Ruler")
                        .checked(false)
                        .disabled(true),
                    NativeMenuItem::new("delete", "Delete").destructive(),
                ],
                json!([
                    {"id": "wrap", "title": "Wrap", "attributes": off, "state": "on"},
                    {"id": "ruler", "title": "Ruler", "attributes": {"disabled": true, "destructive": false}, "state": "off"},
                    {"id": "delete", "title": "Delete", "attributes": {"disabled": false, "destructive": true}},
                ]),
            ),
            (
                "iOS: separators make inline groups, empty ones dropped",
                InlineGroups,
                vec![
                    NativeMenuItem::separator(),
                    NativeMenuItem::new("a", "A"),
                    NativeMenuItem::separator(),
                    NativeMenuItem::separator(),
                    NativeMenuItem::new("b", "B"),
                ],
                json!([
                    {"title": "", "displayInline": true, "subactions": [{"id": "a", "title": "A", "attributes": off}]},
                    {"title": "", "displayInline": true, "subactions": [{"id": "b", "title": "B", "attributes": off}]},
                ]),
            ),
            (
                "iOS: submenus nest, with their own groups",
                InlineGroups,
                nested(),
                json!([
                    {"title": "", "displayInline": true, "subactions": [{"id": "copy", "title": "Copy", "attributes": off}]},
                    {"title": "", "displayInline": true, "subactions": [{"title": "Share", "subactions": [
                        {"title": "", "displayInline": true, "subactions": [{"id": "mail", "title": "Mail", "attributes": off}]},
                        {"title": "", "displayInline": true, "subactions": [{"title": "More", "subactions": [
                            {"id": "x", "title": "X", "attributes": off}]}]},
                    ]}]},
                ]),
            ),
            (
                "Android: separator rows, one nesting level",
                SeparatorRows,
                nested(),
                json!([
                    {"id": "copy", "title": "Copy", "attributes": off},
                    {"separator": true},
                    {"title": "Share", "subactions": [{"id": "mail", "title": "Mail", "attributes": off}]},
                ]),
            ),
            (
                "an empty submenu is left out",
                InlineGroups,
                vec![
                    NativeMenuItem::new("a", "A"),
                    NativeMenuItem::submenu("Empty", vec![]),
                ],
                json!([{"id": "a", "title": "A", "attributes": off}]),
            ),
        ];
        for (name, grouping, items, want) in rows {
            assert_eq!(rn_menu_actions(&items, grouping), want, "{name}");
        }
    }

    #[test]
    fn shows_rows_rows() {
        // (name, rows, whether the menu shows)
        let rows = [
            ("no rows", vec![], false),
            (
                "separators only",
                vec![NativeMenuItem::separator(), NativeMenuItem::separator()],
                false,
            ),
            (
                "a disabled row shows",
                vec![NativeMenuItem::new("a", "A").disabled(true)],
                true,
            ),
            (
                "a submenu shows",
                vec![NativeMenuItem::submenu("More", vec![])],
                true,
            ),
        ];
        for (name, items, want) in rows {
            assert_eq!(shows_rows(&items), want, "{name}");
        }
    }

    #[test]
    fn plan_rows() {
        let choice = |title: &str, enabled, checked, command| Row::Choice {
            title: SharedString::from(title.to_string()),
            enabled,
            checked,
            command,
        };
        // (name, items, planned rows, ids in command order): GPUI Kit's tagging rule.
        let rows = [
            (
                "rows get commands in order",
                vec![
                    NativeMenuItem::new("copy", "Copy"),
                    NativeMenuItem::new("paste", "Paste"),
                ],
                vec![
                    choice("Copy", true, false, Some(0)),
                    choice("Paste", true, false, Some(1)),
                ],
                vec!["copy", "paste"],
            ),
            (
                "a disabled row has no command",
                vec![
                    NativeMenuItem::new("a", "A").disabled(true),
                    NativeMenuItem::new("b", "B"),
                ],
                vec![
                    choice("A", false, false, None),
                    choice("B", true, false, Some(0)),
                ],
                vec!["b"],
            ),
            (
                "checked is a check mark, unchecked and destructive are plain",
                vec![
                    NativeMenuItem::new("w", "Wrap").checked(true),
                    NativeMenuItem::new("x", "X").checked(false),
                    NativeMenuItem::new("d", "Delete").destructive(),
                ],
                vec![
                    choice("Wrap", true, true, Some(0)),
                    choice("X", true, false, Some(1)),
                    choice("Delete", true, false, Some(2)),
                ],
                vec!["w", "x", "d"],
            ),
            (
                "submenus share the commands",
                vec![
                    NativeMenuItem::new("r", "Rename"),
                    NativeMenuItem::separator(),
                    NativeMenuItem::submenu("Share", vec![NativeMenuItem::new("mail", "Mail")]),
                ],
                vec![
                    choice("Rename", true, false, Some(0)),
                    Row::Separator,
                    Row::Submenu {
                        title: "Share".into(),
                        enabled: true,
                        rows: vec![choice("Mail", true, false, Some(1))],
                    },
                ],
                vec!["r", "mail"],
            ),
        ];
        for (name, items, want, want_ids) in rows {
            let mut ids = Vec::new();
            assert_eq!(plan(&items, &mut ids), want, "{name}");
            let ids: Vec<&str> = ids.iter().map(MenuItemId::as_str).collect();
            assert_eq!(ids, want_ids, "{name}");
        }
    }
}
