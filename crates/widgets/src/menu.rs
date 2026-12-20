// Ported from longbridge/gpui-kit crates/component/src/menu/popup_menu.rs, dropdown_menu.rs, context_menu.rs and
// menu_item.rs, and the shortcut text from kbd.rs (`Kbd::format`), @ 57db94a (gpui-base has no menu). Copyright
// 2024 - 2026 Longbridge. Apache-2.0, see third_party/gpui-kit/LICENSE.
// The submenu pointer grace area (`Grace`, `point_in_polygon`) is ported from radix-ui/primitives
// packages/react/menu/src/menu.tsx @ eb3a2b7 (`GraceIntent`, `isPointInPolygon`, `isPointerInGraceArea`). Copyright
// (c) 2022 WorkOS. MIT, see third_party/radix/LICENSE.
//
// Kept: items as data (command, check, separator, label, submenu, action, custom element, leading slot, danger), Up
// and Down skipping what cannot be chosen and wrapping, Right and Left opening and closing submenus by the side they
// open on, activation closing the whole menu and running the command or dispatching the action to the action
// context, focus going back where it was, a press outside closing it, a context menu at the pointer (right click,
// long press, Shift+F10, the Menu key) whose long press is claimed before the children's and falls through an empty
// menu to the enclosing one, a reopened menu keeping the focus it first captured, the trigger's tooltip hidden on open,
// min/max width with truncated labels, max height with scrolling, the highlighted row kept in view, opening scrolled
// to the checked row, the hover-out rule, separators collapsed, rows numbered for screen readers, submenus named
// after their row, the shortcut hint from the action's key binding.
// Changed: one `MenuState` holds the open path as a list of levels (component: a `PopupMenu` entity per submenu with
// parent links); Escape closes one level (WAI-ARIA menu pattern; component closes the chain, as macOS); every look
// value is the theme's (component: its own theme, icons, `Kbd`); the menu fades with `motion.open`/`close`; the
// scroll offsets come from the rows as painted (component: the scroll handle's children; rows here sit in groups);
// the shortcut text picks macOS glyphs by the running OS (component: by the build target), iOS included.
// Added: Home and End, type-ahead, radio items, the trigger's Up and Down open it on the last or first item,
// Right and Left mirrored in right-to-left layout and rows mirrored with them, menu and item roles with checked and
// expanded state, groups for radio sets and labelled sections, `close_on_select`, `on_open_change` and a controlled
// `open`, Tab closing the menu (WAI-ARIA).
// Dropped: links, the external-link icon, `check_side`, the scrollbar (Parallax has none yet), the app menu bar and
// native menus, the thread-local trigger chain (GPUI's bubble order does the same: the innermost region runs first).

//! Menus: a dropdown menu on a button and a context menu on any element, with submenus, check and radio items,
//! separators, labels, custom rows and shortcut hints. Keyboard follows the WAI-ARIA menu pattern. See
//! docs/widgets-menu.md.

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
    time::Duration,
};

use web_time::Instant;

use gpui::{
    Action, Anchor, AnyElement, App, Bounds, ClickEvent, Context, ElementId, Entity, FocusHandle,
    HitboxBehavior, Hsla, InteractiveElement as _, IntoElement, KeyBinding, KeyContext,
    KeyDownEvent, LongPressEvent, Modifiers, MouseButton, OperatingSystem, ParentElement as _,
    Pixels, Point, Render, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, TouchPhase, Window,
    accesskit::HasPopup, accesskit::Toggled, actions, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px,
};
use parallax_motion::{Motion, Transition};

use crate::adaptive::{
    NativeOverlay, NativeOverlayAnswer, NativeOverlayRow, OverlayPresentation, OverlaySurface,
    present_native,
};
use crate::dialog::DialogId;
use crate::part_draw::{Anchored, AnchoredCell, grow_from_anchor, record_anchor, selection_pill};
use crate::{
    A11yDisabledExt as _, ActiveTheme as _, Align, Button, ControlSize, DeferredPopover,
    GlobalState, LayoutDirection, Modals, POPUP_PRIORITY, Placement, Popup, Positioner,
    Selectable as _,
    actions::{
        Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectRight, SelectUp,
    },
    glass::morph_material,
    ink::pressable,
    layout_direction::Mirror,
    logical_anchor,
    positioner::window_margin,
    root::advance_focus,
    root::{Tab, TabPrev},
    roving,
    state_style::{Customize, State, StateStyle, StyleSheet},
    styled::StyledExt as _,
    theme_text::Typeset as _,
    theme_tokens::MaterialExt as _,
    theme_tokens::{ColorTokens, MotionTokens},
    tooltip::TooltipLayer,
    type_ahead::{MENU_TIMEOUT, TypeAhead, type_ahead},
};

actions!(
    menu,
    [
        /// Opens the context menu of the focused element, as a right click on it would: Shift+F10 and the Menu key,
        /// the keyboard's ways to a context menu on Windows and Linux (component's `ShowContextMenu`).
        ShowContextMenu
    ]
);

const CONTEXT: &str = "Menu";
const BUTTON_CONTEXT: &str = "MenuButton";
const CONTEXT_MENU_CONTEXT: &str = "ContextMenu";

/// How many frames a row asked to scroll into view waits to be painted before it is given up (component's
/// `SCROLL_TO_CHECKED_FRAMES`).
const SCROLL_FRAMES: u8 = 4;

/// How long the pointer may take to cross from a submenu's row to the submenu (Radix's 300 ms grace timer).
const GRACE_DURATION: Duration = Duration::from_millis(300);

/// How far the grace area's tip reaches back past the exit point, so that point is inside it (Radix's 5 px bleed).
const GRACE_BLEED: Pixels = px(5.);

pub(crate) fn init(cx: &mut App) {
    // Key → action in an open menu, on its trigger and on a context menu's region. Extend with a row per key.
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
        KeyBinding::new("space", Confirm { secondary: false }, Some(CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("tab", Tab, Some(CONTEXT)),
        KeyBinding::new("shift-tab", TabPrev, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(BUTTON_CONTEXT)),
        KeyBinding::new("up", SelectUp, Some(BUTTON_CONTEXT)),
        KeyBinding::new("shift-f10", ShowContextMenu, Some(CONTEXT_MENU_CONTEXT)),
        KeyBinding::new("menu", ShowContextMenu, Some(CONTEXT_MENU_CONTEXT)),
    ]);
}

type OnSelect = Rc<dyn Fn(&mut Window, &mut App)>;
type OnOpenChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;
/// Builds part of a row (a leading icon, a custom label) on every render.
type RowElement = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// What a menu row is.
#[derive(Clone)]
enum ItemKind {
    Command,
    Checkbox(bool),
    Radio(bool),
    Submenu(Rc<[MenuItem]>),
    Label,
    Separator,
}

impl ItemKind {
    /// Kind → (accessibility role, can be highlighted and chosen). Extend with a row per kind.
    fn row(&self) -> (Option<Role>, bool) {
        match self {
            ItemKind::Command | ItemKind::Submenu(_) => (Some(Role::MenuItem), true),
            ItemKind::Checkbox(_) => (Some(Role::MenuItemCheckBox), true),
            ItemKind::Radio(_) => (Some(Role::MenuItemRadio), true),
            ItemKind::Label => (Some(Role::Label), false),
            ItemKind::Separator => (None, false),
        }
    }

    fn checked(&self) -> Option<bool> {
        match self {
            ItemKind::Checkbox(checked) | ItemKind::Radio(checked) => Some(*checked),
            ItemKind::Command | ItemKind::Submenu(_) | ItemKind::Label | ItemKind::Separator => {
                None
            }
        }
    }
}

/// What choosing a row does.
#[derive(Clone)]
enum Select {
    /// Runs the app's handler.
    Handler(OnSelect),
    /// Dispatches the action to the menu's action context (or where focus went back to).
    Action(Rc<dyn Action>),
}

/// One row of a menu.
#[derive(Clone)]
pub struct MenuItem {
    kind: ItemKind,
    label: SharedString,
    shortcut: Option<SharedString>,
    disabled: bool,
    danger: bool,
    close_on_select: bool,
    accessibility_id: Option<SharedString>,
    select: Option<Select>,
    leading: Option<RowElement>,
    content: Option<RowElement>,
}

impl MenuItem {
    fn with_kind(kind: ItemKind, label: impl Into<SharedString>) -> Self {
        Self {
            kind,
            label: label.into(),
            shortcut: None,
            disabled: false,
            danger: false,
            close_on_select: true,
            accessibility_id: None,
            select: None,
            leading: None,
            content: None,
        }
    }

    /// A command.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self::with_kind(ItemKind::Command, label)
    }

    /// An option that is on or off (`Role::MenuItemCheckBox`).
    pub fn checkbox(label: impl Into<SharedString>, checked: bool) -> Self {
        Self::with_kind(ItemKind::Checkbox(checked), label)
    }

    /// One of a group of exclusive options (`Role::MenuItemRadio`); the app keeps one checked. Radio rows between
    /// two separators are announced as one group.
    pub fn radio(label: impl Into<SharedString>, checked: bool) -> Self {
        Self::with_kind(ItemKind::Radio(checked), label)
    }

    /// A row that opens `items` beside it. The submenu is named after the row.
    pub fn submenu(
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        Self::with_kind(ItemKind::Submenu(items.into_iter().collect()), label)
    }

    /// A line between groups. A separator at the start or end, or next to another, is not drawn.
    pub fn separator() -> Self {
        Self::with_kind(ItemKind::Separator, "")
    }

    /// A group heading: shown, never chosen; the rows after it, up to the next separator, are announced as a group
    /// with this name.
    pub fn label(text: impl Into<SharedString>) -> Self {
        Self::with_kind(ItemKind::Label, text)
    }

    /// The shortcut hint shown at the row's end and announced by screen readers ("Ctrl+C"). It binds nothing; a row
    /// with an [`action`](Self::action) shows the action's key binding without it.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// A disabled row is shown but skipped by the keyboard and never chosen.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A destructive command (delete, discard): drawn in `colors.danger`, muted while disabled.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Whether choosing the row closes the menu (on by default). Off, a check row can be flipped several times in
    /// one visit; its `on_select` still runs.
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    /// The identifier accessibility clients and UI tests see for the row's node.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Runs when the row is chosen, after the menu closed.
    pub fn on_select(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.select = Some(Select::Handler(Rc::new(handler)));
        self
    }

    /// Dispatches `action` when the row is chosen, to the menu's
    /// [`action_context`](MenuBuilder::action_context) or else to where focus went back to; the row shows the
    /// action's key binding as its shortcut.
    pub fn action(mut self, action: Box<dyn Action>) -> Self {
        self.select = Some(Select::Action(Rc::from(action)));
        self
    }

    /// An element before the label: an icon, an avatar, a swatch.
    pub fn leading<E: IntoElement>(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.leading = Some(Rc::new(move |window, cx| {
            build(window, cx).into_any_element()
        }));
        self
    }

    /// Draws `build`'s element in place of the label text. The label stays the row's accessible name and what
    /// type-ahead matches.
    pub fn content<E: IntoElement>(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Rc::new(move |window, cx| {
            build(window, cx).into_any_element()
        }));
        self
    }

    fn choosable(&self) -> bool {
        self.kind.row().1 && !self.disabled
    }

    fn submenu_items(&self) -> Option<&Rc<[MenuItem]>> {
        match &self.kind {
            ItemKind::Submenu(items) if !self.disabled => Some(items),
            _ => None,
        }
    }

    fn action_ref(&self) -> Option<&dyn Action> {
        match &self.select {
            Some(Select::Action(action)) => Some(action.as_ref()),
            Some(Select::Handler(_)) | None => None,
        }
    }

    /// What choosing the row runs, once the menu state is no longer borrowed; `focus` is where an action goes.
    fn chosen(&self, focus: Option<FocusHandle>) -> Option<OnSelect> {
        match self.select.clone()? {
            Select::Handler(handler) => Some(handler),
            Select::Action(action) => Some(Rc::new(move |window, cx| {
                if let Some(focus) = &focus {
                    focus.focus(window, cx);
                }
                window.dispatch_action(action.boxed_clone(), cx);
            })),
        }
    }
}

/// Whether a menu has anything to show: an empty menu never opens (component's `is_empty`), so a context menu's
/// press falls through to the enclosing one.
fn has_rows(items: &[MenuItem]) -> bool {
    items.iter().any(|item| item.kind.row().1)
}

/// The runs of rows between separators, empty runs left out: a separator is drawn only between two runs, so one at
/// the start or end, or next to another, never shows (component's `separator()` and its trailing-separator filter).
pub(crate) fn sections(items: &[MenuItem]) -> Vec<Range<usize>> {
    let mut sections = Vec::new();
    let mut start = 0;
    for (index, item) in items.iter().enumerate() {
        if matches!(item.kind, ItemKind::Separator) {
            if index > start {
                sections.push(start..index);
            }
            start = index + 1;
        }
    }
    if items.len() > start {
        sections.push(start..items.len());
    }
    sections
}

/// How a run of rows is announced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section {
    /// Rows on their own.
    Plain,
    /// A group: its radio rows are one exclusive set (WAI-ARIA menu: `group` holding `menuitemradio`).
    Group,
    /// A group named by its first row, a label.
    Labelled,
}

/// The rows of a run → how they are announced. Extend with a row per kind of run.
pub(crate) fn section(rows: &[MenuItem]) -> Section {
    let labelled = rows
        .first()
        .is_some_and(|row| matches!(row.kind, ItemKind::Label));
    let radios = rows
        .iter()
        .any(|row| matches!(row.kind, ItemKind::Radio(_)));
    match (labelled, radios) {
        (true, _) => Section::Labelled,
        (false, true) => Section::Group,
        (false, false) => Section::Plain,
    }
}

/// Each row's (position, set size) for screen readers ("2 of 3"): rows a group holds are numbered within it, the
/// others across the menu; separators and labels are not numbered (component: numbered without separators).
pub(crate) fn set_positions(items: &[MenuItem]) -> Vec<Option<(usize, usize)>> {
    // Choosable rows keyed by their set: the group's first row, or `None` for the menu itself.
    let mut members: Vec<(Option<usize>, usize)> = Vec::new();
    for range in sections(items) {
        let set = match section(&items[range.clone()]) {
            Section::Plain => None,
            Section::Group | Section::Labelled => Some(range.start),
        };
        members.extend(
            range
                .filter(|index| items[*index].kind.row().1)
                .map(|index| (set, index)),
        );
    }
    let mut numbers = vec![None; items.len()];
    for (set, index) in &members {
        let in_set = members.iter().filter(|(other, _)| other == set);
        let position = in_set.clone().filter(|(_, row)| row <= index).count();
        numbers[*index] = Some((position, in_set.count()));
    }
    numbers
}

/// A row's (text colour, background), from (muted: disabled or not choosable, danger, highlighted) (component's
/// `danger_text_color` and highlight). Extend with a row per state.
pub(crate) fn row_colors(
    colors: &ColorTokens,
    muted: bool,
    danger: bool,
    highlighted: bool,
) -> (Hsla, Option<Hsla>) {
    match (muted, danger, highlighted) {
        (true, _, _) => (colors.muted_foreground, None),
        (false, true, true) => (colors.danger_foreground, Some(colors.danger)),
        (false, true, false) => (colors.danger, None),
        (false, false, true) => (colors.accent_foreground, Some(colors.accent)),
        (false, false, false) => (colors.surface_foreground, None),
    }
}

/// Key name → (macOS and iOS glyph, other platforms' name) (component's `Kbd::format`). The modifiers use the first
/// four rows. Keys not listed show capitalised ("a" → "A", "f10" → "F10"). Extend with a row per key.
const KEY_NAMES: [(&str, &str, &str); 15] = [
    ("ctrl", "⌃", "Ctrl"),
    ("alt", "⌥", "Alt"),
    ("shift", "⇧", "Shift"),
    ("cmd", "⌘", "Win"),
    ("space", "Space", "Space"),
    ("backspace", "⌫", "Backspace"),
    ("delete", "⌫", "Delete"),
    ("escape", "⎋", "Esc"),
    ("enter", "⏎", "Enter"),
    ("pagedown", "Page Down", "Page Down"),
    ("pageup", "Page Up", "Page Up"),
    ("left", "←", "Left"),
    ("right", "→", "Right"),
    ("up", "↑", "Up"),
    ("down", "↓", "Down"),
];

/// A keystroke as a menu shows it on `os`: "⌃⇧⌘S" on Apple systems, "Ctrl+Shift+S" elsewhere (component's
/// `Kbd::format`, in its modifier order ⌃⌥⇧⌘ / Ctrl+Alt+Shift+Win).
pub fn shortcut_text(modifiers: &Modifiers, key: &str, os: OperatingSystem) -> String {
    let apple = matches!(os, OperatingSystem::Mac | OperatingSystem::Ios);
    let name = |key: &str| {
        KEY_NAMES
            .iter()
            .find(|(name, ..)| *name == key)
            .map(|(_, glyph, word)| if apple { *glyph } else { *word }.to_string())
            .unwrap_or_else(|| {
                let mut chars = key.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(chars).collect()
                })
            })
    };
    let held = [
        (modifiers.control, "ctrl"),
        (modifiers.alt, "alt"),
        (modifiers.shift, "shift"),
        (modifiers.platform, "cmd"),
    ];
    let mut parts: Vec<String> = held
        .iter()
        .filter(|(down, _)| *down)
        .map(|(_, key)| name(key))
        .collect();
    parts.push(name(key));
    parts.join(if apple { "" } else { "+" })
}

/// The shortcut shown for `action`: its key binding where it would be dispatched (the `handles`, in order), else a
/// binding with no key context.
fn bound_shortcut(
    action: &dyn Action,
    handles: &[FocusHandle],
    window: &Window,
    os: OperatingSystem,
) -> Option<SharedString> {
    let binding = handles
        .iter()
        .find_map(|handle| window.highest_precedence_binding_for_action_in(action, handle))
        .or_else(|| {
            window.highest_precedence_binding_for_action_in_context(action, KeyContext::default())
        })?;
    let keystroke = binding.keystrokes().first()?;
    Some(shortcut_text(keystroke.modifiers(), keystroke.key(), os).into())
}

/// A move of the highlight: the one rule every widget shares.
pub(crate) use crate::roving::Step as Nav;

/// The row `nav` moves the highlight to, skipping rows that cannot be chosen, wrapping at the ends (component's
/// `select_down`/`select_up`: Down from nothing is the first row, Up from nothing the last).
pub(crate) fn navigate(items: &[MenuItem], from: Option<usize>, nav: Nav) -> Option<usize> {
    let choosable: Vec<bool> = items.iter().map(MenuItem::choosable).collect();
    roving::step(&choosable, from, nav, roving::WRAP)
}

/// What Right or Left does in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Horizontal {
    /// Opens the highlighted submenu.
    Open,
    /// Closes this submenu, back to its parent.
    Close,
}

/// Right to left, Left opens and Right closes.
impl Mirror for Horizontal {
    fn mirrored(self) -> Self {
        match self {
            Horizontal::Open => Horizontal::Close,
            Horizontal::Close => Horizontal::Open,
        }
    }
}

/// What Right (`right`) or Left does in `direction`: submenus open toward the end edge.
pub(crate) fn horizontal(right: bool, direction: LayoutDirection) -> Horizontal {
    direction.mirror(match right {
        true => Horizontal::Open,
        false => Horizontal::Close,
    })
}

/// Where a row scrolled into view lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollAlign {
    /// The least scrolling that shows it all (keyboard moves).
    Nearest,
    /// The first row in view (opening on the checked row, as a native picker opens on its value).
    Top,
}

/// The vertical scroll offset (0 or below) that brings `row` into `viewport`, both as painted at `offset`, kept within
/// `max` (component's `scroll_to_item` and `scroll_to_checked_item`).
pub(crate) fn scroll_offset(
    offset: Pixels,
    max: Pixels,
    viewport: Bounds<Pixels>,
    row: Bounds<Pixels>,
    align: ScrollAlign,
) -> Pixels {
    let delta = match align {
        ScrollAlign::Top => viewport.top() - row.top(),
        ScrollAlign::Nearest if row.top() < viewport.top() => viewport.top() - row.top(),
        ScrollAlign::Nearest if row.bottom() > viewport.bottom() => {
            viewport.bottom() - row.bottom()
        }
        ScrollAlign::Nearest => px(0.),
    };
    (offset + delta).min(px(0.)).max(-max)
}

/// A row waiting to be scrolled into view once it has been painted.
struct ScrollTo {
    row: usize,
    align: ScrollAlign,
    frames_left: u8,
}

/// Whether `point` is inside `polygon` (Radix's `isPointInPolygon`, after substack/point-in-polygon).
pub(crate) fn point_in_polygon(point: Point<Pixels>, polygon: &[Point<Pixels>]) -> bool {
    let mut inside = false;
    let mut j = polygon.len().saturating_sub(1);
    for (i, a) in polygon.iter().enumerate() {
        let b = polygon[j];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < (b.x - a.x) * ((point.y - a.y) / (b.y - a.y)) + a.x
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// The way from an open submenu's row to the submenu: while the pointer is inside it, rows of level `depth` it
/// crosses do not take the highlight (Radix's `GraceIntent`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grace {
    depth: usize,
    area: [Point<Pixels>; 5],
    until: Instant,
}

impl Grace {
    /// The area from where the pointer left the row (`exit`) to the submenu's near and far edges.
    pub(crate) fn toward(
        depth: usize,
        exit: Point<Pixels>,
        submenu: Bounds<Pixels>,
        now: Instant,
    ) -> Self {
        let right = submenu.center().x > exit.x;
        let (bleed, near, far) = match right {
            true => (-GRACE_BLEED, submenu.left(), submenu.right()),
            false => (GRACE_BLEED, submenu.right(), submenu.left()),
        };
        Self {
            depth,
            area: [
                point(exit.x + bleed, exit.y),
                point(near, submenu.top()),
                point(far, submenu.top()),
                point(far, submenu.bottom()),
                point(near, submenu.bottom()),
            ],
            until: now + GRACE_DURATION,
        }
    }

    /// Whether a row of level `depth` under `position` at `now` keeps its hands off.
    pub(crate) fn holds(&self, depth: usize, position: Point<Pixels>, now: Instant) -> bool {
        self.depth == depth && now < self.until && point_in_polygon(position, &self.area)
    }
}

/// One open level: the root menu, or a submenu opened from the row highlighted one level up.
struct Level {
    focus: FocusHandle,
    highlighted: Option<usize>,
    /// The level's surface as last painted: a press inside any level is not a press outside the menu.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Each row's bounds as last painted: a submenu opens beside its row, and a row scrolls into view by them.
    rows: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    scroll: ScrollHandle,
    scroll_to: Option<ScrollTo>,
    /// A submenu's own entrance, 0 to 1 (`MenuMotion::submenu`); the root level stays at 1 (it fades with the menu).
    reveal: Motion<f32>,
    /// How far the highlight has lit its row, 0 to 1, restarted on each new row (`MenuMotion::highlight`).
    lit: Motion<f32>,
}

impl Level {
    /// A level highlighting `highlighted`, scrolling `scroll_to` into view, and entering with `entrance` (`None`:
    /// shown at once).
    fn new(
        cx: &mut App,
        highlighted: Option<usize>,
        scroll_to: Option<(usize, ScrollAlign)>,
        entrance: Option<Transition>,
    ) -> Self {
        let reduce_motion = cx.theme().motion.reduce_motion;
        let mut reveal =
            Motion::new(if entrance.is_some() { 0. } else { 1. }).with_reduce_motion(reduce_motion);
        if let Some(entrance) = entrance {
            reveal.to(1., entrance);
        }
        Self {
            focus: cx.focus_handle(),
            highlighted,
            bounds: Rc::default(),
            rows: Rc::default(),
            scroll: ScrollHandle::new(),
            scroll_to: scroll_to.map(|(row, align)| ScrollTo {
                row,
                align,
                frames_left: SCROLL_FRAMES,
            }),
            reveal,
            lit: Motion::new(1.).with_reduce_motion(reduce_motion),
        }
    }

    /// Scrolls the row asked for into view once it has been painted; asks for another frame until then.
    fn scroll_into_view(&mut self, window: &Window) {
        let Some(scroll_to) = &mut self.scroll_to else {
            return;
        };
        let row = self.rows.borrow().get(scroll_to.row).copied();
        let viewport = self.scroll.bounds();
        match row {
            Some(row) if row.size.height > px(0.) && viewport.size.height > px(0.) => {
                let offset = self.scroll.offset();
                let y = scroll_offset(
                    offset.y,
                    self.scroll.max_offset().y,
                    viewport,
                    row,
                    scroll_to.align,
                );
                self.scroll.set_offset(point(offset.x, y));
                self.scroll_to = None;
            }
            _ if scroll_to.frames_left > 0 => {
                scroll_to.frames_left -= 1;
                window.request_animation_frame();
            }
            _ => self.scroll_to = None,
        }
    }
}

/// Where the root menu shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Placing {
    /// Below its trigger (a dropdown menu).
    Trigger,
    /// At a point (a context menu: the pointer, or a corner of the focused element).
    At(Point<Pixels>),
    /// In a bottom sheet, asked for (a dropdown menu's adaptive presentation): opening turns it into `InSheet`.
    Sheet,
    /// In the bottom sheet the menu opened, closed by its id (a dialog may open over it, or the app close it).
    InSheet(DialogId),
    /// In a sheet the person (a drag, the scrim, back) or the app closed: closing the menu has no sheet left to close.
    SheetClosed,
    /// In the native presenter's menu, which answers once.
    Native,
    /// Under a lifted preview of the context menu's element, painted here before the lift (docs/widgets-menu-preview.md).
    Preview(Bounds<Pixels>),
}

impl Placing {
    /// Where a dropdown menu asked as `presentation` opens now, by the device dispatching (a press or a key).
    fn presented(presentation: OverlayPresentation, window: &Window, cx: &App) -> Placing {
        // Surface → placing. Add a row with a new surface.
        match presentation.resolve(window, cx) {
            OverlaySurface::Popover => Placing::Trigger,
            OverlaySurface::Sheet => Placing::Sheet,
            OverlaySurface::Native => Placing::Native,
        }
    }
}

/// The menu's lifecycle.
enum Stage {
    Closed,
    Open {
        placing: Placing,
        levels: Vec<Level>,
        previous_focus: Option<FocusHandle>,
        /// Held while open: popups opened from inside know they are nested.
        _registration: DeferredPopover,
    },
    /// Fading out: drawn, no longer answering input.
    Closing {
        placing: Placing,
    },
}

/// The visible pieces of a menu, each styled with [`MenuBuilder::part`] (docs/widgets-styling.md). Extend with a
/// variant per new piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MenuPart {
    /// Each level's panel: the root menu and every submenu. The menu's own `Styled` calls style it too.
    Surface,
    /// A row.
    Item,
    /// A row's [`leading`](MenuItem::leading) element's box.
    ItemIcon,
    /// A row's label (or its [`content`](MenuItem::content)).
    ItemLabel,
    /// A row's shortcut hint.
    ItemShortcut,
    /// The check or radio mark's box.
    Check,
    /// A submenu row's arrow.
    SubmenuIndicator,
    /// The line between groups.
    Separator,
    /// A [`label`](MenuItem::label) row.
    GroupLabel,
    /// G27: the pill behind the selected item.
    SelectionPill,
}

/// Every transition a menu runs (docs/widgets-styling.md), from the theme's motion tokens unless the app sets one
/// with [`MenuBuilder::motion`]. Reduce motion still applies to each.
#[derive(Clone)]
#[non_exhaustive]
pub struct MenuMotion {
    /// The menu fading in.
    pub open: Transition,
    /// The menu fading out.
    pub close: Transition,
    /// A submenu fading in beside its row.
    pub submenu: Transition,
    /// The highlight lighting a new row.
    pub highlight: Transition,
}

impl MenuMotion {
    /// The theme's: `motion.open` and `motion.close`, submenus open like the menu, the highlight follows like a
    /// hover (`motion.hover`).
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            open: motion.open.clone(),
            close: motion.close.clone(),
            submenu: motion.open.clone(),
            highlight: motion.hover.clone(),
        }
    }

    /// Sets how the menu fades in.
    pub fn open(mut self, transition: impl Into<Transition>) -> Self {
        self.open = transition.into();
        self
    }

    /// Sets how the menu fades out.
    pub fn close(mut self, transition: impl Into<Transition>) -> Self {
        self.close = transition.into();
        self
    }

    /// Sets how a submenu fades in beside its row.
    pub fn submenu(mut self, transition: impl Into<Transition>) -> Self {
        self.submenu = transition.into();
        self
    }

    /// Sets how the highlight lights a new row.
    pub fn highlight(mut self, transition: impl Into<Transition>) -> Self {
        self.highlight = transition.into();
        self
    }
}

/// What the app gives a menu on every render besides its items (the [`MenuBuilder`] options and `Styled` calls).
#[derive(Default)]
pub struct MenuOptions {
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    items: Vec<MenuItem>,
    on_open_change: Option<OnOpenChange>,
    open: Option<bool>,
    action_context: Option<FocusHandle>,
    /// The `Styled` calls on the menu: every level's surface.
    style: StyleRefinement,
    parts: StyleSheet<MenuPart>,
    motion: Option<Customize<MenuMotion>>,
    row_size: Option<ControlSize>,
}

/// The options [`DropdownMenu`] and [`ContextMenu`] share.
pub trait MenuBuilder: Sized {
    #[doc(hidden)]
    fn options(&mut self) -> &mut MenuOptions;

    /// The menu's accessible name.
    fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.options().label = Some(label.into());
        self
    }

    #[deprecated(
        since = "0.4.0",
        note = "renamed to `accessibility_label`, as on every widget"
    )]
    /// Renamed to `accessibility_label`.
    fn label(self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label(label)
    }

    /// The identifier accessibility clients and UI tests see for the menu's node.
    fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.options().accessibility_id = Some(id.into());
        self
    }

    /// Which row of the theme's `size.controls` the menu's rows read (padding, gap and, off touch, height). A
    /// [`DropdownMenu`] takes its trigger's [`Button::size`] when this is not set; a [`ContextMenu`] takes
    /// [`ControlSize::Medium`]. While the last input is a touch, a row is still at least `size.min_touch_target` tall.
    fn row_size(mut self, size: ControlSize) -> Self {
        self.options().row_size = Some(size);
        self
    }

    /// Adds rows to the menu, after any already added.
    fn items(mut self, items: impl IntoIterator<Item = MenuItem>) -> Self {
        self.options().items.extend(items);
        self
    }

    /// Runs after the menu opened (`true`) or closed (`false`) by the user: a click, a key, a press outside, a
    /// choice. A controlled menu ([`open`](Self::open)) is told only when that differs from what the app said.
    fn on_open_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.options().on_open_change = Some(Rc::new(handler));
        self
    }

    /// Makes the menu controlled: it opens and closes to follow `open` (a context menu opening this way shows at
    /// its element's start corner). User requests reach the app through [`on_open_change`](Self::on_open_change).
    fn open(mut self, open: bool) -> Self {
        self.options().open = Some(open);
        self
    }

    /// Where rows with an [`action`](MenuItem::action) dispatch it and look up its key binding (component's
    /// `action_context`). Without it, actions go to where focus returns.
    fn action_context(mut self, focus: FocusHandle) -> Self {
        self.options().action_context = Some(focus);
        self
    }

    /// Styles one part of every row or level, over the theme's look (`.part(MenuPart::Item, |s| s.px(px(20.)))`).
    fn part(mut self, part: MenuPart, style: impl FnOnce(StateStyle) -> StateStyle) -> Self {
        let parts = std::mem::take(&mut self.options().parts);
        self.options().parts = parts.part(part, style);
        self
    }

    /// Styles one part while its row is in `state`, over the part's style.
    fn part_state(
        mut self,
        part: MenuPart,
        state: State,
        style: impl FnOnce(StateStyle) -> StateStyle,
    ) -> Self {
        let parts = std::mem::take(&mut self.options().parts);
        self.options().parts = parts.part_state(part, state, style);
        self
    }

    /// Changes the menu's transitions, starting from the theme's (`.motion(|m| m.open(Spring::default()))`).
    fn motion(mut self, build: impl Fn(MenuMotion) -> MenuMotion + 'static) -> Self {
        self.options().motion = Some(Rc::new(build));
        self
    }
}

/// A menu's state across frames, kept for its element id.
pub struct MenuState {
    items: Rc<[MenuItem]>,
    /// This render's options (the items moved into `items`).
    options: MenuOptions,
    /// A dropdown's trigger as last painted: a press on it belongs to its own toggle, not to "outside".
    trigger: Rc<Cell<Bounds<Pixels>>>,
    /// A context menu's element as last painted: Shift+F10 and a controlled open show the menu at its start corner.
    /// `None` until it is painted.
    region: Rc<Cell<Option<Bounds<Pixels>>>>,
    stage: Stage,
    type_ahead: TypeAhead,
    grace: Option<Grace>,
    /// How far the menu shows, 0 to 1: `MenuMotion::open` and `close`.
    reveal: Motion<f32>,
    /// This render's transitions: the theme's, changed by the app's `motion`.
    motion: MenuMotion,
    /// This render's part styles, shared with the rows (which build app elements while the state is read).
    parts: Rc<StyleSheet<MenuPart>>,
    /// Where the menu landed against its trigger or point, for the grow from the anchor (G9).
    anchored: AnchoredCell,
    /// How far a context menu's element is lifted into its preview, 0 to 1 (springs past 1): `preview.open`/`close`.
    lift: Motion<f32>,
    /// This render's preview tokens: the context menu's, else the theme's.
    preview: MenuPreviewTokens,
}

impl MenuState {
    fn new(cx: &mut App) -> Self {
        Self {
            items: Rc::from([]),
            options: MenuOptions::default(),
            trigger: Rc::default(),
            region: Rc::default(),
            stage: Stage::Closed,
            type_ahead: TypeAhead::Idle,
            grace: None,
            reveal: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
            motion: MenuMotion::from_theme(&cx.theme().motion),
            parts: Rc::default(),
            anchored: AnchoredCell::default(),
            lift: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
            preview: cx.theme().parts.menu_preview,
        }
    }

    /// Whether the menu is open.
    pub fn is_open(&self) -> bool {
        matches!(self.stage, Stage::Open { .. })
    }

    /// Each open level's highlighted row, root first.
    pub fn highlighted_path(&self) -> Vec<Option<usize>> {
        match &self.stage {
            Stage::Open { levels, .. } => levels.iter().map(|level| level.highlighted).collect(),
            Stage::Closed | Stage::Closing { .. } => Vec::new(),
        }
    }

    fn levels_mut(&mut self) -> Option<&mut Vec<Level>> {
        match &mut self.stage {
            Stage::Open { levels, .. } => Some(levels),
            Stage::Closed | Stage::Closing { .. } => None,
        }
    }

    /// The items of open level `depth` (0 is the root menu).
    fn items_at(&self, depth: usize) -> Option<Rc<[MenuItem]>> {
        let Stage::Open { levels, .. } = &self.stage else {
            return None;
        };
        let mut items = self.items.clone();
        for level in levels.get(..depth)? {
            let next = items.get(level.highlighted?)?.submenu_items()?.clone();
            items = next;
        }
        Some(items)
    }

    /// Tells the app the menu opened or closed, unless its controlled `open` already says so.
    fn announce(&self, open: bool, window: &mut Window, cx: &mut App) {
        if self.options.open == Some(open) {
            return;
        }
        if let Some(handler) = self.options.on_open_change.clone() {
            window.defer(cx, move |window, cx| handler(open, window, cx));
        }
    }

    /// Opens at `placing` with the highlight `nav` gives (`None`: nothing highlighted, a pointer opened it), and
    /// focuses the menu. An empty menu stays closed. Whether it opened.
    fn open(
        &mut self,
        placing: Placing,
        nav: Option<Nav>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !has_rows(&self.items) {
            return false;
        }
        // Reopening (a second right click, Shift+F10 inside the menu) keeps the focus the menu first took over.
        let (previous_focus, reopened) = match std::mem::replace(&mut self.stage, Stage::Closed) {
            Stage::Open {
                previous_focus,
                placing,
                ..
            } => {
                // The sheet it was in goes, so a reopened menu never leaves one behind.
                if let Placing::InSheet(id) = placing {
                    let _ = Modals::close_id(id, window, cx);
                }
                (previous_focus, true)
            }
            Stage::Closed | Stage::Closing { .. } => (window.focused(cx), false),
        };
        let highlighted = nav.and_then(|nav| navigate(&self.items, None, nav));
        let scroll_to = match highlighted {
            Some(row) => Some((row, ScrollAlign::Nearest)),
            None => self
                .items
                .iter()
                .position(|item| item.kind.checked() == Some(true))
                .map(|row| (row, ScrollAlign::Top)),
        };
        let level = Level::new(cx, highlighted, scroll_to, None);
        // First, so a sheet records where focus goes back to.
        let placing = match placing {
            Placing::Sheet => open_sheet(cx.entity(), self.options.label.clone(), window, cx),
            Placing::Native => {
                let overlay = NativeOverlay {
                    anchor: self.trigger.get(),
                    label: self.options.label.clone(),
                    rows: native_rows(&self.items),
                };
                let state = cx.entity();
                let answer: NativeOverlayAnswer = Box::new(move |path, window, cx| {
                    let handler = state.update(cx, |state, cx| {
                        // A menu code closed (or reopened elsewhere) while the OS menu was up takes no pick.
                        if !matches!(
                            state.stage,
                            Stage::Open {
                                placing: Placing::Native,
                                ..
                            }
                        ) {
                            return None;
                        }
                        let item = path.and_then(|path| item_at(&state.items, &path));
                        state.close(window, cx);
                        item.filter(MenuItem::choosable)
                            .and_then(|item| item.chosen(state.options.action_context.clone()))
                    });
                    if let Some(handler) = handler {
                        handler(window, cx);
                    }
                });
                present_native(overlay, answer, window, cx);
                Placing::Native
            }
            Placing::Trigger
            | Placing::At(_)
            | Placing::InSheet(_)
            | Placing::SheetClosed
            | Placing::Preview(_) => placing,
        };
        level.focus.focus(window, cx);
        self.stage = Stage::Open {
            placing,
            levels: vec![level],
            previous_focus,
            _registration: GlobalState::register_deferred_popover(cx),
        };
        self.grace = None;
        // A tooltip on the trigger hides only on a left press; the menu opening over it must not leave it up.
        if let Some(tooltips) = TooltipLayer::layer(window, cx) {
            tooltips.update(cx, |tooltips, cx| tooltips.dismiss(cx));
        }
        self.reveal.to(1., self.motion.open.clone());
        // Only a preview lifts. Only a `Preview` placing draws the lift, so a menu reopened elsewhere (a right click
        // over a lifted one) drops it at once rather than animating a lift nobody sees.
        match placing {
            Placing::Preview(_) => self.lift.to(1., self.preview.open),
            Placing::Trigger
            | Placing::At(_)
            | Placing::Sheet
            | Placing::InSheet(_)
            | Placing::SheetClosed
            | Placing::Native => self.lift.set(0.),
        }
        if !reopened {
            self.announce(true, window, cx);
        }
        cx.notify();
        true
    }

    /// Closes every level and gives focus back where it was, if focus was in the menu.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Stage::Open {
            placing,
            levels,
            previous_focus,
            ..
        } = std::mem::replace(&mut self.stage, Stage::Closed)
        else {
            return;
        };
        let placing = match placing {
            Placing::InSheet(id) => {
                let _ = Modals::close_id(id, window, cx);
                Placing::SheetClosed
            }
            Placing::Trigger
            | Placing::Sheet
            | Placing::At(_)
            | Placing::SheetClosed
            | Placing::Native
            | Placing::Preview(_) => placing,
        };
        let had_focus = window.focused(cx).is_none()
            || levels
                .iter()
                .any(|level| level.focus.contains_focused(window, cx));
        if had_focus {
            match previous_focus {
                Some(previous) => previous.focus(window, cx),
                None => window.blur(cx),
            }
        }
        self.stage = Stage::Closing { placing };
        self.grace = None;
        self.reveal.to(0., self.motion.close.clone());
        self.lift.to(0., self.preview.close);
        self.announce(false, window, cx);
        cx.notify();
    }

    fn highlight(&mut self, depth: usize, index: Option<usize>, cx: &mut Context<Self>) {
        let transition = self.motion.highlight.clone();
        if let Some(levels) = self.levels_mut() {
            levels.truncate(depth + 1);
            if let Some(level) = levels.get_mut(depth) {
                if index.is_some() && level.highlighted != index {
                    level.lit.set(0.);
                    level.lit.to(1., transition);
                }
                level.highlighted = index;
            }
            cx.notify();
        }
    }

    /// Highlights `index` at `depth` from the keyboard, scrolling it into view.
    fn highlight_by_key(&mut self, depth: usize, index: Option<usize>, cx: &mut Context<Self>) {
        self.highlight(depth, index, cx);
        if let Some(level) = self.levels_mut().and_then(|levels| levels.get_mut(depth)) {
            level.scroll_to = index.map(|row| ScrollTo {
                row,
                align: ScrollAlign::Nearest,
                frames_left: SCROLL_FRAMES,
            });
        }
    }

    fn navigate(&mut self, depth: usize, nav: Nav, cx: &mut Context<Self>) {
        let (Some(items), Some(levels)) = (self.items_at(depth), self.levels_mut()) else {
            return;
        };
        let from = levels.get(depth).and_then(|level| level.highlighted);
        let to = navigate(&items, from, nav);
        self.highlight_by_key(depth, to, cx);
    }

    /// Opens the submenu of the row highlighted at `depth`, if it is one; `focus`: move focus and the highlight
    /// into it (keyboard), else leave both (pointer hover). Whether a submenu opened.
    fn open_submenu(
        &mut self,
        depth: usize,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(items) = self.items_at(depth) else {
            return false;
        };
        let Some(levels) = self.levels_mut() else {
            return false;
        };
        let Some(submenu) = levels
            .get(depth)
            .and_then(|level| level.highlighted)
            .and_then(|index| items.get(index))
            .and_then(MenuItem::submenu_items)
        else {
            return false;
        };
        let highlighted = focus.then(|| navigate(submenu, None, Nav::First)).flatten();
        let entrance = self.motion.submenu.clone();
        let Some(levels) = self.levels_mut() else {
            return false;
        };
        levels.truncate(depth + 1);
        let level = Level::new(
            cx,
            highlighted,
            highlighted.map(|row| (row, ScrollAlign::Nearest)),
            Some(entrance),
        );
        if focus {
            level.focus.focus(window, cx);
        }
        levels.push(level);
        cx.notify();
        true
    }

    /// Closes the submenu at `depth` (and deeper) and focuses its parent, keeping the parent's highlight on the row
    /// that opened it.
    fn close_submenu(&mut self, depth: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(levels) = self.levels_mut() else {
            return;
        };
        if depth == 0 || depth >= levels.len() {
            return;
        }
        levels.truncate(depth);
        if let Some(parent) = levels.last() {
            parent.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn on_horizontal(
        &mut self,
        depth: usize,
        right: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match horizontal(right, LayoutDirection::global(cx)) {
            Horizontal::Open => {
                self.open_submenu(depth, true, window, cx);
            }
            Horizontal::Close => self.close_submenu(depth, window, cx),
        }
    }

    /// Escape: a submenu closes back to its parent; the root menu closes.
    fn on_escape(&mut self, depth: usize, window: &mut Window, cx: &mut Context<Self>) {
        if depth == 0 {
            self.close(window, cx);
        } else {
            self.close_submenu(depth, window, cx);
        }
    }

    /// Tab and Shift+Tab: the whole menu closes and focus moves on from where it went back to (WAI-ARIA menu).
    fn on_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        match forward {
            true => advance_focus(window, cx, |window, cx| window.focus_next(cx)),
            false => advance_focus(window, cx, |window, cx| window.focus_prev(cx)),
        }
    }

    /// Chooses row `index` at `depth`: a submenu opens; a command closes the menu (unless it stays open on select)
    /// and returns what to run, for the caller to run once this state is no longer borrowed.
    fn choose(
        &mut self,
        depth: usize,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<OnSelect> {
        let item = self.items_at(depth)?.get(index)?.clone();
        if !item.choosable() {
            return None;
        }
        self.highlight(depth, Some(index), cx);
        if self.open_submenu(depth, true, window, cx) {
            return None;
        }
        if !item.close_on_select {
            // Focus stays in the open menu, so an action goes up from there.
            return item.chosen(None);
        }
        self.close(window, cx);
        item.chosen(self.options.action_context.clone())
    }

    fn on_type(&mut self, depth: usize, text: &str, now: Instant, cx: &mut Context<Self>) {
        let Some(items) = self.items_at(depth) else {
            return;
        };
        let from = self
            .levels_mut()
            .and_then(|levels| levels.get(depth))
            .and_then(|level| level.highlighted);
        let labels: Vec<(&str, bool)> = items
            .iter()
            .map(|item| (item.label.as_ref(), item.choosable()))
            .collect();
        let query = self.type_ahead.push(text, now, MENU_TIMEOUT);
        if let Some(index) = type_ahead(&labels, query, from) {
            self.highlight_by_key(depth, Some(index), cx);
        }
    }

    /// The pointer is over row `index` at `depth`: it takes the highlight and opens its submenu, unless the pointer is
    /// on its way to the open submenu of a sibling.
    fn on_pointer_over(
        &mut self,
        depth: usize,
        index: usize,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = window.mouse_position();
        // GPUI may report entering this row before leaving the submenu's row, so the area can start here too.
        let grace = self
            .grace
            .take()
            .or_else(|| self.grace_toward_submenu(depth, position, now));
        if grace
            .as_ref()
            .is_some_and(|grace| grace.holds(depth, position, now))
        {
            self.grace = grace;
            return;
        }
        self.highlight(depth, Some(index), cx);
        self.open_submenu(depth, false, window, cx);
        let focus = self
            .levels_mut()
            .and_then(|levels| levels.get(depth))
            .map(|level| level.focus.clone());
        if let Some(focus) = focus
            && !focus.is_focused(window)
        {
            focus.focus(window, cx);
        }
    }

    /// The grace area from `position` toward the submenu open at `depth + 1`, if one is.
    fn grace_toward_submenu(
        &mut self,
        depth: usize,
        position: Point<Pixels>,
        now: Instant,
    ) -> Option<Grace> {
        let submenu = self.levels_mut()?.get(depth + 1)?.bounds.get();
        Some(Grace::toward(depth, position, submenu, now))
    }

    /// The pointer left row `index` at `depth`. Leaving the row of an open submenu starts the grace area toward it;
    /// leaving another highlighted row clears the highlight, unless a key press ended the hover (component's
    /// hover-out rule).
    fn on_pointer_left(
        &mut self,
        depth: usize,
        index: usize,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let highlighted = self
            .levels_mut()
            .and_then(|levels| levels.get(depth))
            .and_then(|level| level.highlighted);
        if highlighted != Some(index) {
            return;
        }
        match self.grace_toward_submenu(depth, window.mouse_position(), now) {
            Some(grace) => self.grace = Some(grace),
            None if !window.last_input_was_keyboard() => self.highlight(depth, None, cx),
            None => {}
        }
    }

    /// A press at `position` outside the deepest level: outside every level and the trigger, it closes the menu.
    fn on_press_outside(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let on_trigger = self.trigger.get().contains(&position);
        let inside = on_trigger
            || self.levels_mut().is_some_and(|levels| {
                levels
                    .iter()
                    .any(|level| level.bounds.get().contains(&position))
            });
        // A menu in a sheet leaves presses outside it to the sheet: its scrim, grabber and back close it.
        let in_sheet = matches!(
            self.stage,
            Stage::Open {
                placing: Placing::InSheet(_),
                ..
            }
        );
        if !inside && !in_sheet {
            self.close(window, cx);
        }
    }
}

impl Render for MenuState {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Runs `choose` and then the chosen command's handler, outside the state's borrow.
fn choose(
    state: &Entity<MenuState>,
    depth: usize,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let handler = state.update(cx, |state, cx| state.choose(depth, index, window, cx));
    if let Some(handler) = handler {
        handler(window, cx);
    }
}

/// The start of every menu render: takes this render's options, samples the reveal, ends a finished close, follows
/// a controlled `open` (opening at `placing`; with no place yet, a context menu whose element is not painted, the
/// open waits a frame), and scrolls rows asked for into view.
fn prepare(
    state: &Entity<MenuState>,
    mut options: MenuOptions,
    placing: Option<Placing>,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    state.update(cx, |state, cx| {
        state.items = std::mem::take(&mut options.items).into();
        let theme = MenuMotion::from_theme(&cx.theme().motion);
        state.motion = match options.motion.take() {
            Some(change) => change(theme),
            None => theme,
        };
        state.parts = Rc::new(std::mem::take(&mut options.parts));
        state.options = options;
        let reveal = state.reveal.sample(window, cx);
        let lift = state.lift.sample(window, cx);
        // Drawn while closing until it has faded out and its preview is down (at once if it never showed).
        if matches!(state.stage, Stage::Closing { .. }) && reveal <= 0. && lift <= 0. {
            state.stage = Stage::Closed;
        }
        // Items can change while open: drop levels whose submenu row is gone.
        let valid = (1..=state.levels_mut().map_or(0, |levels| levels.len()))
            .take_while(|depth| state.items_at(*depth - 1).is_some())
            .count();
        if let Some(levels) = state.levels_mut() {
            levels.truncate(valid.max(1));
        }
        match (state.options.open, state.is_open(), placing) {
            (Some(true), false, Some(placing)) => {
                state.open(placing, None, window, cx);
            }
            (Some(true), false, None) => window.request_animation_frame(),
            (Some(false), true, _) => state.close(window, cx),
            (Some(_), _, _) | (None, _, _) => {}
        }
        for level in state.levels_mut().into_iter().flatten() {
            level.scroll_into_view(window);
            level.reveal.sample(window, cx);
            level.lit.sample(window, cx);
        }
        reveal
    })
}

/// The root menu's surface, with every open submenu as a deferred child beside its row. `None` when closed.
fn render_menu(
    state: &Entity<MenuState>,
    reveal: f32,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let menu = state.read(cx);
    let open = menu.is_open();
    if matches!(menu.stage, Stage::Closed) {
        return None;
    }
    let (label, accessibility_id) = (
        menu.options.label.clone(),
        menu.options.accessibility_id.clone(),
    );
    let depths = match &menu.stage {
        Stage::Open { levels, .. } => levels.len(),
        Stage::Closed | Stage::Closing { .. } => 1,
    };
    let mut submenus = Vec::new();
    for depth in (1..depths).rev() {
        let (row, name) = state.update(cx, |state, _| {
            let parent_items = state.items_at(depth - 1)?;
            let levels = state.levels_mut()?;
            let parent = levels.get(depth - 1)?;
            let index = parent.highlighted?;
            let row = parent.rows.borrow().get(index).copied()?;
            Some((row, parent_items.get(index)?.label.clone()))
        })?;
        // A submenu is named after its row (component: `accessibility_label` from the item's label).
        let surface = render_level(state, depth, Some(name), None, reveal, open, window, cx)?;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let margin = cx.theme().size.overlay_margin;
        submenus.push(
            deferred(
                Positioner::side(row)
                    .placement(if rtl {
                        Placement::Left
                    } else {
                        Placement::Right
                    })
                    .align(Align::Start)
                    .margin(margin)
                    .occlude()
                    .child(room_cap(surface, window, cx)),
            )
            .with_priority(POPUP_PRIORITY + depth)
            .into_any_element(),
        );
    }
    let root = render_level(state, 0, label, accessibility_id, reveal, open, window, cx)?;
    let root = grow_from_anchor(
        root,
        cx.theme().parts.menu_open,
        reveal,
        &state.read(cx).anchored,
    );
    Some(
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .child(root)
            .children(submenus)
            .into_any_element(),
    )
}

/// Caps a submenu or context menu at the window's height less its margins and insets (a dropdown's `Popup` caps
/// its own, at the room on the side it opens): the menu shrinks into it and its rows scroll.
fn room_cap(menu: AnyElement, window: &Window, cx: &App) -> AnyElement {
    let margin = window_margin(window, cx.theme().size.overlay_margin, None);
    let height = (window.viewport_size().height - margin.top - margin.bottom).max(px(0.));
    div()
        .flex()
        .flex_col()
        .max_h(height)
        .child(menu)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_level(
    state: &Entity<MenuState>,
    depth: usize,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    reveal: f32,
    open: bool,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let menu = state.read(cx);
    let items = match open {
        true => menu.items_at(depth)?,
        false => menu.items.clone(),
    };
    let level = match &menu.stage {
        Stage::Open { levels, .. } => levels.get(depth).map(|level| {
            (
                level.focus.clone(),
                level.highlighted,
                level.bounds.clone(),
                level.rows.clone(),
                level.scroll.clone(),
                level.reveal.value(),
                level.lit.value(),
            )
        }),
        Stage::Closed | Stage::Closing { .. } => None,
    };
    let deepest = match &menu.stage {
        Stage::Open { levels, .. } => levels.len() == depth + 1,
        Stage::Closed | Stage::Closing { .. } => false,
    };
    let previous_focus = match &menu.stage {
        Stage::Open { previous_focus, .. } => previous_focus.clone(),
        Stage::Closed | Stage::Closing { .. } => None,
    };
    // Where a row's action would be dispatched, in the order its key binding is looked up (component's
    // `render_key_binding`).
    let shortcut_handles: Vec<FocusHandle> = menu
        .options
        .action_context
        .iter()
        .chain(previous_focus.iter())
        .chain(level.as_ref().map(|(focus, ..)| focus))
        .cloned()
        .collect();
    let os = cx.platform_info().os;
    let theme = cx.theme();
    let parts = theme
        .styles
        .menu
        .then(&StyleSheet::instance(
            MenuPart::Surface,
            &menu.options.style,
        ))
        .then(&menu.parts);
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let (surface, shadow) = (theme.material.menu, theme.shadow.md.clone());
    // G15: a look that morphs grows a trigger's top menu out of the trigger as the reveal runs (`bounds` and the
    // trigger's are as last laid out; a menu opened at a point has no trigger to grow from).
    let trigger = menu.trigger.get();
    let placed = level
        .as_ref()
        .map(|(_, _, bounds, .., entered, _)| (bounds.get(), *entered));
    let surface = match (theme.material.glass.morph, depth, placed) {
        (true, 0, Some((content, entered))) if trigger.size.width > px(0.) => {
            morph_material(surface, trigger, content, radius.md, reveal * entered)
        }
        (true, _, _) | (false, _, _) => surface,
    };
    let metrics = size.control(menu.options.row_size.unwrap_or(ControlSize::Medium));
    // The existing touch rule: a finger needs the touch target; a pointer takes the row size's own height.
    let row_height = match window.last_input_was_touch() {
        true => metrics.height.max(size.min_touch_target),
        false => metrics.height,
    };
    let (body, scale) = (theme.text.body, cx.text_scale_factor());
    let rtl = LayoutDirection::global(cx).is_rtl();
    let viewport = window.viewport_size();
    let max_width = size
        .menu_max_width
        .min(viewport.width - size.overlay_margin * 2.);
    let (highlighted, bounds, rows, scroll, entered, lit) = match &level {
        Some((_, highlighted, bounds, rows, scroll, entered, lit)) => (
            *highlighted,
            Some(bounds.clone()),
            Some(rows.clone()),
            Some(scroll.clone()),
            *entered,
            *lit,
        ),
        None => (None, None, None, None, 1., 1.),
    };
    if let Some(rows) = &rows {
        rows.borrow_mut().resize(items.len(), Bounds::default());
    }
    let numbers = set_positions(&items);

    let mut row_element = |index: usize, item: &MenuItem, names_group: bool| {
        let (role, choosable_kind) = item.kind.row();
        // A label that names its group is read as the group's name, not again as a node.
        let role = role.filter(|_| !names_group);
        let is_highlighted = highlighted == Some(index);
        let choosable = choosable_kind && !item.disabled;
        let in_set = numbers.get(index).copied().flatten();
        let expanded =
            matches!(item.kind, ItemKind::Submenu(_)).then(|| is_highlighted && !deepest && open);
        let indicator = match item.kind.checked() {
            Some(true) if matches!(item.kind, ItemKind::Radio(_)) => "•",
            Some(true) => "✓",
            Some(false) | None => "",
        };
        let arrow = match (&item.kind, rtl) {
            (ItemKind::Submenu(_), false) => "›",
            (ItemKind::Submenu(_), true) => "‹",
            _ => "",
        };
        let (foreground, background) = row_colors(
            &colors,
            item.disabled || !choosable_kind,
            item.danger,
            is_highlighted && choosable,
        );
        // The row's states, for part-state styles. Extend with a row per state.
        // (the highlighted row is `Selected`, an open submenu's row `Open`)
        let states: Vec<State> = [
            (is_highlighted && choosable, State::Selected),
            (item.kind.checked() == Some(true), State::Checked),
            (expanded == Some(true), State::Open),
            (item.disabled, State::Disabled),
        ]
        .into_iter()
        .filter_map(|(on, state)| on.then_some(state))
        .collect();
        let style = |part| parts.resolve(part, &states);
        let row_part = match item.kind {
            ItemKind::Label => MenuPart::GroupLabel,
            ItemKind::Command
            | ItemKind::Checkbox(_)
            | ItemKind::Radio(_)
            | ItemKind::Submenu(_)
            | ItemKind::Separator => MenuPart::Item,
        };
        let shortcut = item
            .shortcut
            .clone()
            .or_else(|| bound_shortcut(item.action_ref()?, &shortcut_handles, window, os));
        let leading = item.leading.as_ref().map(|build| {
            div()
                .flex()
                .items_center()
                .refine_style(&style(MenuPart::ItemIcon))
                .child(build(window, cx))
        });
        let content = match &item.content {
            Some(build) => build(window, cx),
            None => item.label.clone().into_any_element(),
        };
        // G27: the pill on a checked row's leading edge.
        let pill = cx.theme().parts.pill.enabled && item.kind.checked() == Some(true);
        div()
            .id(("menu-item", index))
            .debug_selector(|| format!("menu-item:{}", item.label))
            .when_some(role, |this, role| this.role(role))
            .when_some(item.accessibility_id.clone(), |this, id| {
                this.accessibility_id(id)
            })
            .aria_label(item.label.clone())
            .when_some(shortcut.clone(), |this, keys| this.aria_keyshortcuts(keys))
            .when_some(item.kind.checked(), |this, checked| {
                this.aria_toggled(if checked {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(expanded, |this, expanded| {
                this.aria_expanded(expanded).aria_has_popup(HasPopup::Menu)
            })
            .when_some(in_set, |this, (position, size)| {
                this.aria_position_in_set(position).aria_size_of_set(size)
            })
            .when(choosable && is_highlighted && open, |this| {
                this.aria_active_descendant()
            })
            .flex()
            // Right-to-left rows run from the right: check mark, label, shortcut, arrow.
            .map(|this| match rtl {
                true => this.flex_row_reverse(),
                false => this.flex_row(),
            })
            .items_center()
            .gap(metrics.gap)
            .min_h(row_height)
            .px(metrics.padding_x)
            .rounded(radius.sm)
            .text_color(foreground)
            // The highlight lights up with `MenuMotion::highlight`.
            .when_some(background, |this, background| {
                this.bg(background.opacity(lit))
            })
            .when(choosable_kind, |this| {
                this.child(
                    div()
                        .w(body.size)
                        .refine_style(&style(MenuPart::Check))
                        .child(indicator),
                )
            })
            .children(leading)
            .child(
                div()
                    .debug_selector(|| format!("menu-label:{}", item.label))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(rtl, |this| this.text_right())
                    .refine_style(&style(MenuPart::ItemLabel))
                    .child(content),
            )
            .when_some(shortcut, |this, keys| {
                this.child(
                    div()
                        .debug_selector(|| format!("menu-shortcut:{}", item.label))
                        .text_color(colors.muted_foreground)
                        .refine_style(&style(MenuPart::ItemShortcut))
                        .child(keys),
                )
            })
            .when(!arrow.is_empty(), |this| {
                this.child(
                    div()
                        .refine_style(&style(MenuPart::SubmenuIndicator))
                        .child(arrow),
                )
            })
            .refine_style(&style(row_part))
            .when(pill, |this| {
                this.relative().child(selection_pill(
                    colors.primary,
                    &style(MenuPart::SelectionPill),
                ))
            })
            .map(|this| {
                pressable(
                    this,
                    ("menu-item-ink", index),
                    Some(is_highlighted && choosable),
                    false,
                    window,
                    cx,
                )
            })
            .when(open && choosable, |this| {
                let (hover_state, move_state, click_state) =
                    (state.clone(), state.clone(), state.clone());
                this.on_hover(move |hovered, window, cx| {
                    let now = cx.background_executor().now();
                    hover_state.update(cx, |state, cx| match hovered {
                        true => state.on_pointer_over(depth, index, now, window, cx),
                        false => state.on_pointer_left(depth, index, now, window, cx),
                    });
                })
                // A row the grace area passed over takes the highlight on the pointer's next move (Radix: pointermove).
                .on_mouse_move(move |_, window, cx| {
                    let now = cx.background_executor().now();
                    move_state.update(cx, |state, cx| {
                        let highlighted = state
                            .levels_mut()
                            .and_then(|levels| levels.get(depth))
                            .and_then(|level| level.highlighted);
                        if highlighted != Some(index) {
                            state.on_pointer_over(depth, index, now, window, cx);
                        }
                    });
                })
                .on_click(move |_: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    choose(&click_state, depth, index, window, cx);
                })
            })
            .when_some(rows.clone(), |this, rows| {
                this.child(
                    canvas(
                        move |bounds, _, _| {
                            if let Some(row) = rows.borrow_mut().get_mut(index) {
                                *row = bounds;
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full()
                    .top_0()
                    .left_0(),
                )
            })
            .a11y_disabled(item.disabled)
            .into_any_element()
    };

    let mut blocks = Vec::new();
    for (number, range) in sections(&items).into_iter().enumerate() {
        if number > 0 {
            blocks.push(
                div()
                    .my(metrics.gap / 2.)
                    .h(size.border_width)
                    .flex_shrink_0()
                    .bg(colors.border)
                    .refine_style(&parts.resolve(MenuPart::Separator, &[]))
                    .into_any_element(),
            );
        }
        let rows = &items[range.clone()];
        let kind = section(rows);
        let elements: Vec<AnyElement> = range
            .clone()
            .map(|index| {
                let names_group = kind == Section::Labelled && index == range.start;
                row_element(index, &items[index], names_group)
            })
            .collect();
        match kind {
            Section::Plain => blocks.extend(elements),
            Section::Group | Section::Labelled => blocks.push(
                div()
                    .id(("menu-group", range.start))
                    .role(Role::Group)
                    .when(kind == Section::Labelled, |this| {
                        this.aria_label(rows[0].label.clone())
                    })
                    .flex()
                    .flex_col()
                    .children(elements)
                    .into_any_element(),
            ),
        }
    }

    let element = div()
        .id(("menu", depth))
        .debug_selector(|| format!("menu-level-{depth}"))
        .role(Role::Menu)
        .when_some(label, |this, label| this.aria_label(label))
        .when_some(accessibility_id, |this, id| this.accessibility_id(id))
        .opacity(reveal * entered)
        .flex()
        .flex_col()
        .min_w(metrics.height * 4.)
        .max_w(max_width)
        // Shrinks to the room the popup leaves (Popup caps a dropdown, `room_cap` the others); the rows scroll.
        .min_h_0()
        .p(metrics.gap / 2.)
        .material(surface)
        .text_color(colors.surface_foreground)
        .typeset(body, scale)
        .border(size.border_width)
        .border_color(colors.border)
        .rounded(radius.lg)
        .shadow(shadow)
        .occlude()
        // The theme's look, then the theme sheet, the menu's own `Styled` calls and the Surface part's style.
        .refine_style(&parts.resolve(MenuPart::Surface, &[]))
        .child(
            div()
                .id(("menu-rows", depth))
                .flex()
                .flex_col()
                .min_h_0()
                .max_h(size.menu_max_height)
                .overflow_y_scroll()
                .when_some(scroll.clone(), |this, scroll| this.track_scroll(&scroll))
                .children(blocks),
        )
        .children(scroll.and_then(|scroll| {
            crate::Scrollbars::Auto.bar(
                ("menu-scrollbar", depth),
                &scroll,
                crate::ScrollbarAxis::Vertical,
            )
        }))
        .when_some(level, |this, (focus, ..)| {
            let (confirm_state, type_state, out_state) =
                (state.clone(), state.clone(), state.clone());
            let state = state.clone();
            let on = move |f: fn(&mut MenuState, usize, &mut Window, &mut Context<MenuState>)| {
                let state = state.clone();
                move |window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| f(state, depth, window, cx))
                }
            };
            let next = on(|s, d, _, cx| s.navigate(d, Nav::Next, cx));
            let prev = on(|s, d, _, cx| s.navigate(d, Nav::Previous, cx));
            let first = on(|s, d, _, cx| s.navigate(d, Nav::First, cx));
            let last = on(|s, d, _, cx| s.navigate(d, Nav::Last, cx));
            let left = on(|s, d, w, cx| s.on_horizontal(d, false, w, cx));
            let right = on(|s, d, w, cx| s.on_horizontal(d, true, w, cx));
            let escape = on(MenuState::on_escape);
            let tab = on(|s, _, w, cx| s.on_tab(true, w, cx));
            let tab_prev = on(|s, _, w, cx| s.on_tab(false, w, cx));
            this.track_focus(&focus)
                .key_context(CONTEXT)
                .on_action(move |_: &SelectDown, window, cx| next(window, cx))
                .on_action(move |_: &SelectUp, window, cx| prev(window, cx))
                .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
                .on_action(move |_: &SelectLast, window, cx| last(window, cx))
                .on_action(move |_: &SelectLeft, window, cx| left(window, cx))
                .on_action(move |_: &SelectRight, window, cx| right(window, cx))
                .on_action(move |_: &Cancel, window, cx| escape(window, cx))
                .on_action(move |_: &Tab, window, cx| tab(window, cx))
                .on_action(move |_: &TabPrev, window, cx| tab_prev(window, cx))
                .on_action(move |_: &Confirm, window, cx| {
                    let index = confirm_state
                        .update(cx, |state, _| state.levels_mut()?.get(depth)?.highlighted);
                    if let Some(index) = index {
                        choose(&confirm_state, depth, index, window, cx);
                    }
                })
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let keystroke = &event.keystroke;
                    let modified = keystroke.modifiers.control
                        || keystroke.modifiers.alt
                        || keystroke.modifiers.platform
                        || keystroke.modifiers.function;
                    let Some(text) = keystroke.key_char.as_deref() else {
                        return;
                    };
                    if modified || text.trim().is_empty() {
                        return;
                    }
                    let now = cx.background_executor().now();
                    type_state.update(cx, |state, cx| state.on_type(depth, text, now, cx));
                })
                .when(deepest, |this| {
                    this.on_mouse_down_out(move |event, window, cx| {
                        out_state.update(cx, |state, cx| {
                            state.on_press_outside(event.position, window, cx)
                        });
                    })
                })
        })
        .when_some(bounds, |this, bounds| {
            this.child(
                canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                    .absolute()
                    .size_full()
                    .top_0()
                    .left_0(),
            )
        });
    Some(element.into_any_element())
}

/// A button that opens a menu below it (WAI-ARIA menu button).
///
/// ```text
/// DropdownMenu::new("file")
///     .label("File")
///     .trigger(Button::new("file-button").child("File"))
///     .items([MenuItem::new("Open").action(Box::new(Open)), MenuItem::separator(), …])
/// ```
///
/// Click, tap, Enter or Space on the button toggle it (from the keyboard the first row is highlighted); Down opens
/// it on the first row, Up on the last. Inside: see [`MenuItem`], [`MenuBuilder`] and docs/widgets-menu.md.
#[derive(IntoElement)]
pub struct DropdownMenu {
    id: ElementId,
    options: MenuOptions,
    anchor: Anchor,
    trigger: Option<Button>,
    presentation: OverlayPresentation,
}

impl DropdownMenu {
    /// A menu with no trigger or rows yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            options: MenuOptions::default(),
            anchor: Anchor::TopLeft,
            trigger: None,
            presentation: OverlayPresentation::Auto,
        }
    }

    /// What the open menu shows as: by the size class and the opening device ([`OverlayPresentation::Auto`], the
    /// default: the native menu, else a sheet, for touch on a compact window; a popover otherwise), or the one the
    /// app forces.
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// Which corner of the menu hangs from the trigger (`TopLeft`: below, start-aligned; mirrored in RTL).
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// The button that opens the menu. It reads as expanded while the menu is open.
    pub fn trigger(mut self, trigger: Button) -> Self {
        self.trigger = Some(trigger);
        self
    }
}

impl MenuBuilder for DropdownMenu {
    fn options(&mut self) -> &mut MenuOptions {
        &mut self.options
    }
}

/// Styles the menu's surface (every level's panel), not the trigger: style the `Button` for that.
impl Styled for DropdownMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.options.style
    }
}

impl RenderOnce for DropdownMenu {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| MenuState::new(cx));
        // The rows follow the trigger's control size unless `row_size` says otherwise.
        self.options.row_size = self
            .options
            .row_size
            .or(self.trigger.as_ref().map(Button::control_size));
        let reveal = prepare(&state, self.options, Some(Placing::Trigger), window, cx);
        let open = state.read(cx).is_open();
        let offset = cx.theme().size.overlay_offset;
        // Only a menu below its trigger hangs from it; a sheet draws the menu itself.
        let content = match state.read(cx).stage {
            Stage::Open { placing, .. } | Stage::Closing { placing } => placing,
            Stage::Closed => Placing::Trigger,
        };
        let content = match content {
            Placing::Trigger | Placing::At(_) => render_menu(&state, reveal, window, cx),
            Placing::Sheet
            | Placing::InSheet(_)
            | Placing::SheetClosed
            | Placing::Native
            | Placing::Preview(_) => None,
        };
        let presentation = self.presentation;
        let trigger = self.trigger.map(|trigger| {
            let state = state.clone();
            trigger
                .open(open)
                .aria_has_popup(HasPopup::Menu)
                .on_click(move |event, window, cx| {
                    let nav = event.is_keyboard().then_some(Nav::First);
                    let placing = Placing::presented(presentation, window, cx);
                    state.update(cx, |state, cx| match state.is_open() {
                        true => state.close(window, cx),
                        false => {
                            state.open(placing, nav, window, cx);
                        }
                    });
                })
        });
        let trigger_bounds = state.read(cx).trigger.clone();
        let state_anchored = state.read(cx).anchored.clone();
        let (down, up) = (state.clone(), state);
        let trigger = div().children(trigger).child(
            canvas(
                move |bounds, _, _| trigger_bounds.set(bounds),
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0(),
        );
        let anchored = state_anchored;
        Popup::new(self.id, trigger)
            .anchor(self.anchor)
            .offset(offset)
            .on_position(record_anchor(&anchored, None))
            .key_context(BUTTON_CONTEXT)
            .on_action(move |_: &SelectDown, window, cx| {
                let placing = Placing::presented(presentation, window, cx);
                down.update(cx, |state, cx| {
                    state.open(placing, Some(Nav::First), window, cx)
                });
            })
            .on_action(move |_: &SelectUp, window, cx| {
                let placing = Placing::presented(presentation, window, cx);
                up.update(cx, |state, cx| {
                    state.open(placing, Some(Nav::Last), window, cx)
                });
            })
            .when_some(content, |popup, content| popup.content(content))
    }
}

/// Opens the bottom sheet a dropdown menu shows in (the shared [`crate::adaptive::open_sheet`]): the menu's label as
/// its title, the menu (and its open submenus) as its body. Without a `Root` there is no sheet, and the menu hangs
/// from its trigger.
///
/// Runs inside `MenuState::open`, an update of `state`: it must not read `state` itself (GPUI panics), so the
/// label comes in by value; the sheet's body reads `state` later, at render.
fn open_sheet(
    state: Entity<MenuState>,
    label: Option<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Placing {
    let closed = state.clone();
    let opened = crate::adaptive::open_sheet(
        label,
        None,
        move |window, cx| {
            let reveal = state.read(cx).reveal.value();
            render_menu(&state, reveal, window, cx)
                .into_iter()
                .collect()
        },
        move |window, cx| {
            closed.update(cx, |state, cx| {
                if let Stage::Open { placing, .. } = &mut state.stage {
                    *placing = Placing::SheetClosed;
                }
                state.close(window, cx);
            })
        },
        window,
        cx,
    );
    match opened {
        Some(id) => Placing::InSheet(id),
        None => Placing::Trigger,
    }
}

/// The menu's rows as the native presenter takes them: labels and custom rows become choices with their label;
/// a label row (a section title) becomes a separator, as native menus group by lines.
fn native_rows(items: &[MenuItem]) -> Vec<NativeOverlayRow> {
    items
        .iter()
        .map(|item| match &item.kind {
            ItemKind::Submenu(rows) => NativeOverlayRow::Submenu {
                label: item.label.clone(),
                rows: native_rows(rows),
            },
            ItemKind::Label | ItemKind::Separator => NativeOverlayRow::Separator,
            ItemKind::Command | ItemKind::Checkbox(_) | ItemKind::Radio(_) => {
                NativeOverlayRow::Choice {
                    label: item.label.clone(),
                    disabled: item.disabled,
                    checked: item.kind.checked(),
                    destructive: item.danger,
                }
            }
        })
        .collect()
}

/// The row at `path` (an index per level, as [`native_rows`] numbers them).
fn item_at(items: &[MenuItem], path: &[usize]) -> Option<MenuItem> {
    let (first, rest) = path.split_first()?;
    let item = items.get(*first)?;
    match rest.is_empty() {
        true => Some(item.clone()),
        false => item_at(item.submenu_items()?, rest),
    }
}

/// What [`ContextMenu::preview`] keeps: the app's preview, built once when it is drawn.
type BuildPreview = Box<dyn FnOnce(&mut Window, &mut App) -> AnyElement>;

/// A menu that opens on an element: a right click or long press at the pointer, Shift+F10 or the Menu key at the
/// element's bottom start corner while focus is in it. A region with an empty menu lets the press through to an
/// enclosing context menu; a long press another widget claimed first (a text field selecting) never opens it.
/// A touch long press lifts the element into a preview over what is behind it, blurred and dimmed, with the menu
/// under it (iOS's Haptic Touch; [`PreviewOn`] says when, [`ContextMenu::preview`] draws another preview).
///
/// ```text
/// ContextMenu::new("row-menu").label("Row").child(row).items([MenuItem::new("Delete").danger(), …])
/// ```
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    options: MenuOptions,
    children: Vec<AnyElement>,
    preview_on: PreviewOn,
    preview: Option<BuildPreview>,
    preview_tokens: Option<Box<dyn FnOnce(MenuPreviewTokens) -> MenuPreviewTokens>>,
}

impl ContextMenu {
    /// A context menu with no children or rows yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            options: MenuOptions::default(),
            children: Vec::new(),
            preview_on: PreviewOn::default(),
            preview: None,
            preview_tokens: None,
        }
    }

    /// When the element lifts into a preview: a touch long press by default; [`PreviewOn::TouchAndMouse`] lifts on
    /// a right click too, [`PreviewOn::Never`] keeps the plain menu.
    pub fn preview_on(mut self, on: PreviewOn) -> Self {
        self.preview_on = on;
        self
    }

    /// Draws this in the lifted preview instead of the element (in the element's box; the element hides meanwhile),
    /// as UIKit's `previewProvider`.
    pub fn preview<E: IntoElement>(
        mut self,
        build: impl FnOnce(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.preview = Some(Box::new(move |window, cx| {
            build(window, cx).into_any_element()
        }));
        self
    }

    /// Changes this menu's preview tokens, starting from the theme's (`.preview_tokens(|mut t| { t.lift = 1.1; t })`).
    pub fn preview_tokens(
        mut self,
        change: impl FnOnce(MenuPreviewTokens) -> MenuPreviewTokens + 'static,
    ) -> Self {
        self.preview_tokens = Some(Box::new(change));
        self
    }
}

/// How `opener` opens a context menu at `position`: lifted from `region` when `on` says so and the element has been
/// painted, else at the pointer.
fn opening(
    on: PreviewOn,
    opener: Opener,
    region: Option<Bounds<Pixels>>,
    position: Point<Pixels>,
) -> Placing {
    match (on.lifts(opener), region) {
        (true, Some(region)) => Placing::Preview(region),
        (true, None) | (false, _) => Placing::At(position),
    }
}

impl MenuBuilder for ContextMenu {
    fn options(&mut self) -> &mut MenuOptions {
        &mut self.options
    }
}

/// Styles the menu's surface (every level's panel), not the element it opens on.
impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.options.style
    }
}

impl gpui::ParentElement for ContextMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Where the keyboard opens a context menu: the element's bottom start corner (left, or right in RTL).
fn keyboard_corner(region: Bounds<Pixels>, rtl: bool) -> Point<Pixels> {
    match rtl {
        true => region.bottom_right(),
        false => region.bottom_left(),
    }
}

impl RenderOnce for ContextMenu {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| MenuState::new(cx));
        let direction = LayoutDirection::global(cx);
        let region = state.read(cx).region.clone();
        let corner = region
            .get()
            .map(|region| Placing::At(keyboard_corner(region, direction.is_rtl())));
        let theme_preview = cx.theme().parts.menu_preview;
        let tokens = match self.preview_tokens.take() {
            Some(change) => change(theme_preview),
            None => theme_preview,
        };
        // Under a preview the menu takes the generic menu's look, under the app's own part styles.
        if lifted(&state.read(cx).stage).is_some() {
            let parts = std::mem::take(&mut self.options.parts);
            self.options.parts = elastic_parts(&cx.theme().parts.menu.metrics).then(&parts);
        }
        state.update(cx, |state, _| state.preview = tokens);
        let reveal = prepare(&state, self.options, corner, window, cx);
        let content = render_menu(&state, reveal, window, cx);
        let at = match state.read(cx).stage {
            Stage::Open { placing, .. } | Stage::Closing { placing } => placing,
            Stage::Closed => Placing::Trigger,
        };
        let margin = cx.theme().size.overlay_margin;
        let anchor = logical_anchor(Anchor::TopLeft, direction);
        let anchored = state.read(cx).anchored.clone();
        let preview_on = self.preview_on;
        // A lifted element: the layer with its preview (the element itself unless the app gave one) and the menu
        // hanging under it; the element's place keeps its size meanwhile.
        let (children, layer) = match lifted(&state.read(cx).stage) {
            Some(target) => {
                let (open, lift) = (state.read(cx).is_open(), state.read(cx).lift.value());
                let (in_place, shown) = match self.preview.take() {
                    Some(build) => (
                        div().opacity(0.).children(self.children).into_any_element(),
                        build(window, cx),
                    ),
                    None => (
                        div()
                            .w(target.size.width)
                            .h(target.size.height)
                            .into_any_element(),
                        div().size_full().children(self.children).into_any_element(),
                    ),
                };
                let menu = anchored.get().map(|anchored| anchored.popup.size);
                let dismiss = state.clone();
                let (layer, lifted_bounds, align) = preview_layer(
                    &tokens,
                    target,
                    menu,
                    lift,
                    open,
                    shown,
                    move |window, cx| dismiss.update(cx, |state, cx| state.close(window, cx)),
                    window,
                );
                let align = direction.mirror(align);
                (vec![in_place], Some((layer, lifted_bounds, align)))
            }
            None => (self.children, None),
        };
        // The menu: at its point, or under the lifted preview (flipping above it when there is no room below).
        let menu = content.and_then(|content| match (at, &layer) {
            (Placing::At(point), _) => Some(
                Positioner::corner(anchor, point)
                    .on_position(move |position| {
                        anchored.set(Some(Anchored::new(
                            position,
                            Bounds::new(point, gpui::Size::default()),
                        )))
                    })
                    .margin(margin)
                    .occlude()
                    .child(room_cap(content, window, cx)),
            ),
            (Placing::Preview(_), Some((_, lifted_bounds, align))) => {
                let lifted_bounds = *lifted_bounds;
                Some(
                    Positioner::side(lifted_bounds)
                        .placement(Placement::Bottom)
                        .align(*align)
                        .offset(px(tokens.gap))
                        .on_position(move |position| {
                            anchored.set(Some(Anchored::new(position, lifted_bounds)))
                        })
                        .margin(px(tokens.edge))
                        .occlude()
                        .child(room_cap(content, window, cx)),
                )
            }
            (
                Placing::Trigger
                | Placing::Sheet
                | Placing::InSheet(_)
                | Placing::SheetClosed
                | Placing::Native
                | Placing::Preview(_),
                _,
            ) => None,
        });
        let (mouse, keyboard, touch) = (state.clone(), state.clone(), state);
        let (touch_region, mouse_region) = (region.clone(), region.clone());
        div()
            .id(self.id)
            .key_context(CONTEXT_MENU_CONTEXT)
            // First child, so its long-press listener goes in before the children's: GPUI bubbles last registered
            // first, so a context menu or text field inside claims a long press before this one sees it.
            .child(
                canvas(
                    {
                        let region = region.clone();
                        move |bounds, window, _| {
                            region.set(Some(bounds));
                            window.insert_hitbox(bounds, HitboxBehavior::Normal)
                        }
                    },
                    move |_, hitbox, window, _| {
                        let touch = touch.clone();
                        let region = touch_region.clone();
                        window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                            // Hovered, not just inside: a dialog or popup covering the element has the press.
                            // Claiming it plays the platform's long-press haptic (iOS: heavy, as Flutter's menu).
                            if phase.bubble()
                                && event.phase == TouchPhase::Started
                                && hitbox.is_hovered(window)
                                && !window.default_prevented()
                                && touch.update(cx, |state, cx| {
                                    let placing = opening(
                                        preview_on,
                                        Opener::LongPress,
                                        region.get(),
                                        event.position,
                                    );
                                    state.open(placing, None, window, cx)
                                })
                            {
                                window.prevent_default();
                            }
                        });
                    },
                )
                .absolute()
                .size_full()
                .top_0()
                .left_0(),
            )
            .children(children)
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                if mouse.update(cx, |state, cx| {
                    let placing = opening(
                        preview_on,
                        Opener::RightClick,
                        mouse_region.get(),
                        event.position,
                    );
                    state.open(placing, None, window, cx)
                }) {
                    cx.stop_propagation();
                }
            })
            .on_action(move |_: &ShowContextMenu, window, cx| {
                let rtl = LayoutDirection::global(cx).is_rtl();
                let corner = keyboard_corner(region.get().unwrap_or_default(), rtl);

                if !keyboard.update(cx, |state, cx| {
                    state.open(Placing::At(corner), Some(Nav::First), window, cx)
                }) {
                    cx.propagate();
                }
            })
            // The layer first: deferred draws of one priority paint in order, so the menu lands above it.
            .when_some(layer, |this, (layer, ..)| {
                this.child(deferred(layer).with_priority(POPUP_PRIORITY))
            })
            .when_some(menu, |this, menu| {
                this.child(deferred(menu).with_priority(POPUP_PRIORITY))
            })
    }
}

/// The element a context menu has lifted into its preview, while open or closing.
fn lifted(stage: &Stage) -> Option<Bounds<Pixels>> {
    match stage {
        Stage::Open { placing, .. } | Stage::Closing { placing } => match placing {
            Placing::Preview(target) => Some(*target),
            Placing::Trigger
            | Placing::At(_)
            | Placing::Sheet
            | Placing::InSheet(_)
            | Placing::SheetClosed
            | Placing::Native => None,
        },
        Stage::Closed => None,
    }
}

#[cfg(test)]
mod tests;

/// The generic (neutral) version: the owner's overlay motion, every number a derived field.
pub mod elastic;

/// A context menu's lifted preview: its tokens and layout rules (Flutter's `CupertinoContextMenu`).
pub mod preview;
use preview::{MenuPreviewTokens, Opener, PreviewOn, elastic_parts, preview_layer};
