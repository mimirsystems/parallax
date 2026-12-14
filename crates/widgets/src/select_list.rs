// Ports, from longbridge/gpui-kit crates/component/src @ 57db94a (Copyright 2024 - 2026 Longbridge. Apache-2.0, see
// third_party/gpui-kit/LICENSE): `searchable_list/vec.rs`'s `SelectGroup` (as a group title per item),
// `searchable_list/delegate.rs`'s default `contains` match, `searchable_list/adapter.rs`'s trailing check on the
// chosen row, `select.rs`'s `menu_width`/`menu_max_h` (the list as wide as the trigger) and `cleanable` clear button,
// `list/loading.rs`'s loading rows (one row). From adobe/react-spectrum @ 0621b6d (Copyright 2020 Adobe. Apache-2.0,
// see third_party/react-aria/LICENSE): `react-aria/src/selection/useSelectableCollection.ts`'s rule that only
// keyboard and code moves scroll the active option into view, and `react-stately/src/combobox/useComboBoxState.ts`'s
// rule that an empty list does not open (`allowsEmptyCollection` false). Rows are drawn by GPUI's `uniform_list`, so
// only the visible ones are built (gpui-base's `virtual_list.rs` is not ported).

//! The list behind [`crate::Select`] and [`crate::Combobox`]: which option is active, what a key, a press or a
//! typed letter does to it, and the themed listbox that draws it. Decisions are pure functions over plain values
//! (tested below, one row per state × input); the widgets only apply them. Behaviour follows the WAI-ARIA
//! Authoring Practices' select-only and editable combobox patterns. See docs/widgets-select.md.

use std::{cell::Cell, ops::Range, rc::Rc};

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, ListSizingBehavior, MouseButton,
    ParentElement as _, Pixels, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle, Window, canvas, div,
    prelude::FluentBuilder as _, relative, uniform_list,
};

use parallax_motion::{Motion, Transition};

use crate::adaptive::{OverlayPresentation, OverlaySurface, present_native_choice};
use crate::dialog::DialogId;
use crate::part_draw::{
    AnchoredCell, grow_from_anchor, record_anchor, ring_shadows, selection_pill,
};
use crate::{
    A11yDisabledExt as _, ActiveTheme as _, ControlSize, DeferredPopover, GlobalState,
    LayoutDirection, Modals, MotionTokens, Popup, State, StyleSheet, StyledExt as _,
    actions::{Confirm, SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp},
    ink::pressable,
    part_style::{Pointer, PointerStyle, apply_part, bare},
    roving::{self, Ends, Rule, Step},
    text_field::TextField,
    theme_text::Typeset as _,
    theme_tokens::MaterialExt as _,
};

/// The key context a select's or combobox's outer element takes while its list is open: Tab and Alt+Up commit then.
pub(crate) const OPEN_CONTEXT: &str = "ListOpen";

/// The key context an open select's list takes while a type-ahead search runs: Space then types a space.
pub(crate) const TYPING_CONTEXT: &str = "TypeAhead";

gpui::actions!(
    ui,
    [
        /// Tab while the list is open: choose the active option, close, and move focus on (APG).
        SelectAndTab,
        /// Shift+Tab while the list is open: choose the active option, close, and move focus back.
        SelectAndTabPrev,
        /// Space during a type-ahead search: part of the search ("New York"), else Space's usual choose (APG).
        TypeSpace
    ]
);

/// Keys the ported roots do not bind: Home, End, Page Up and Page Down, Alt+Down (open), and, while open, Alt+Up
/// (choose and close), Tab, and Space during a type-ahead search. One row per key and context; add a row to bind
/// another.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("home", SelectFirst, Some("Select")),
        KeyBinding::new("end", SelectLast, Some("Select")),
        KeyBinding::new("pageup", SelectPageUp, Some("Select")),
        KeyBinding::new("pagedown", SelectPageDown, Some("Select")),
        KeyBinding::new("alt-down", SelectDown, Some("Select")),
        KeyBinding::new("alt-down", SelectDown, Some("Combobox")),
        KeyBinding::new("alt-up", Confirm { secondary: false }, Some(OPEN_CONTEXT)),
        KeyBinding::new(
            "alt-up",
            Confirm { secondary: false },
            Some("ListOpen > TextField"),
        ),
        KeyBinding::new("tab", SelectAndTab, Some(OPEN_CONTEXT)),
        KeyBinding::new("shift-tab", SelectAndTabPrev, Some(OPEN_CONTEXT)),
        KeyBinding::new("space", TypeSpace, Some(TYPING_CONTEXT)),
    ]);
}

/// APG: Page Up and Page Down jump ten options.
pub(crate) const PAGE_SIZE: usize = 10;

/// The glyphs the list draws: the trigger's caret, the clear button and the chosen row's check (gpui-kit's
/// `IconName::ChevronDown`, `Close` and `Check`).
const CARET: &str = "▾";
const CLEAR: &str = "✕";
const CHECK: &str = "✓";

/// One option: the value it stands for, what it reads as, and how it is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SelectItem {
    /// What the option stands for: a select keeps its choice by value when its options change. The label unless
    /// set.
    pub value: SharedString,
    /// The text: drawn, read by screen readers, matched by type-ahead and the combobox filter.
    pub label: SharedString,
    /// A second, muted line under the label (also the option's accessibility description).
    pub description: Option<SharedString>,
    /// A leading glyph or emoji.
    pub icon: Option<SharedString>,
    /// The title of the group the option is in (gpui-kit's `SelectGroup`). Options with the same group sit
    /// together; a new group starts with a divider and, unless its title is empty, a header row.
    pub group: Option<SharedString>,
    /// Drawn muted; the keyboard skips it and it cannot be chosen.
    pub disabled: bool,
}

impl SelectItem {
    /// An option with this label, which is also its value.
    pub fn new(label: impl Into<SharedString>) -> Self {
        let label = label.into();
        Self {
            value: label.clone(),
            label,
            description: None,
            icon: None,
            group: None,
            disabled: false,
        }
    }

    /// Sets the value it stands for, when it differs from the label.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }

    /// Adds a muted second line under the label.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds a leading glyph or emoji.
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Puts the option in the group with this title; an empty title draws only the divider.
    pub fn group(mut self, title: impl Into<SharedString>) -> Self {
        self.group = Some(title.into());
        self
    }

    /// A disabled option is drawn and read, but keys skip it and a press does not choose it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Draws an option's content in place of its label and description: the row (hit box, highlight, check) stays
/// the list's, and the label stays the option's accessibility name.
pub type RenderItem = Rc<dyn Fn(&SelectItem, &mut Window, &mut App) -> AnyElement>;

/// The visible pieces of a select or combobox, each styled with `.part(SelectPart::…, |s| …)` and
/// `.part_state(part, State::…, |s| …)` (docs/widgets-styling.md). States set: a trigger's `FocusVisible`, `Open`,
/// `Invalid`, `Disabled`; an option's `Hovered` (pointer), `Selected` (the highlighted one), `Checked` (the chosen
/// one), `Disabled`; the surface's and loading row's `Busy` (loading).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SelectPart {
    /// The select's trigger box (a combobox's field draws itself).
    Trigger,
    /// The chosen label or placeholder in a select's trigger.
    Value,
    /// The ▾.
    Caret,
    /// The ✕ of a cleanable select or combobox.
    Clear,
    /// The list's surface.
    Surface,
    /// An option row.
    Option,
    /// An option's leading glyph.
    OptionIcon,
    /// An option's second line.
    OptionDescription,
    /// The chosen option's ✓.
    Check,
    /// A group's header row.
    GroupHeader,
    /// The loading row.
    Loading,
    /// The description or error line under a select.
    HelpText,
    /// G27: the pill behind the selected option.
    SelectionPill,
}

/// Every transition a select's or combobox's list runs. Defaults are the theme's (`motion.open`, `motion.close`,
/// `motion.hover`), so an app restyles every list with the theme; one widget overrides with `.motion(|m| …)`.
/// Reduced motion still applies (parallax-motion's `MotionKind` table).
#[derive(Clone)]
#[non_exhaustive]
pub struct SelectMotion {
    /// The list appearing (its opacity 0 → 1).
    pub open: Transition,
    /// The list going away.
    pub close: Transition,
    /// The highlight fading in on a newly active option.
    pub highlight: Transition,
}

impl SelectMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        SelectMotion {
            open: motion.open.clone(),
            close: motion.close.clone(),
            highlight: motion.hover.clone(),
        }
    }

    /// Sets how the list appears.
    pub fn open(mut self, transition: impl Into<Transition>) -> Self {
        self.open = transition.into();
        self
    }

    /// Sets how the list goes away.
    pub fn close(mut self, transition: impl Into<Transition>) -> Self {
        self.close = transition.into();
        self
    }

    /// Sets how the highlight fades in on a newly active option.
    pub fn highlight(mut self, transition: impl Into<Transition>) -> Self {
        self.highlight = transition.into();
        self
    }
}

/// Whether a combobox shows `item` for the typed text.
pub type Filter = Rc<dyn Fn(&SelectItem, &str) -> bool>;

/// The default filter: the label contains the text, ignoring case (gpui-kit's `SearchableListDelegate::matches`).
pub fn contains(item: &SelectItem, query: &str) -> bool {
    item.label.to_lowercase().contains(&query.to_lowercase())
}

/// The APG example's filter: the label starts with the text, ignoring case.
pub fn starts_with(item: &SelectItem, query: &str) -> bool {
    item.label.to_lowercase().starts_with(&query.to_lowercase())
}

/// The indices of the options `filter` keeps for `query`: APG list autocomplete.
pub(crate) fn matches(
    items: &[SelectItem],
    query: &str,
    filter: &dyn Fn(&SelectItem, &str) -> bool,
) -> Vec<usize> {
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| filter(item, query))
        .map(|(ix, _)| ix)
        .collect()
}

/// Where the active option goes. Indices are into the list as shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// The committed option, else the first enabled one.
    Selected,
    First,
    Last,
    Next,
    Previous,
    PageDown,
    PageUp,
    /// This option, if it is enabled.
    Index(usize),
}

/// The popup's state: closed, or open with an active (visually focused) option.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListPopup {
    Closed,
    Open { active: Option<usize> },
}

impl ListPopup {
    pub fn is_open(self) -> bool {
        matches!(self, ListPopup::Open { .. })
    }

    pub fn active(self) -> Option<usize> {
        match self {
            ListPopup::Closed => None,
            ListPopup::Open { active } => active,
        }
    }
}

/// What a key, a pointer or the controlled root asks of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListInput {
    /// Open with the active option at the target.
    Open(Target),
    /// Move the active option while open (keys, code): the list scrolls it into view.
    Highlight(Target),
    /// The pointer is over this option: it becomes active, but the list does not scroll under a still pointer.
    Hover(usize),
    /// Choose the active option and close (Enter, Space, Alt+Up, Tab).
    Commit,
    /// Choose this option and close (a click or tap on it).
    Pick(usize),
    /// Close without choosing (Escape, a press outside).
    Cancel,
}

impl ListInput {
    /// Whether the new active option is scrolled into view: every move but a hover (React Aria scrolls only for
    /// keyboard and code moves).
    pub fn reveals(self) -> bool {
        !matches!(self, ListInput::Hover(_))
    }
}

/// The next popup state and the option to commit, if any. `enabled` has one flag per option shown; `loading` says
/// more are coming. An empty list does not open unless it is loading (React Aria). Inputs that do not apply to the
/// state are rejected: the state comes back unchanged and nothing is committed. Every pair is listed, so a new
/// input or state must say what it does here.
pub(crate) fn transition(
    popup: ListPopup,
    input: ListInput,
    selected: Option<usize>,
    enabled: &[bool],
    loading: bool,
) -> (ListPopup, Option<usize>) {
    use ListInput as In;
    use ListPopup::{Closed, Open};
    let is_enabled = |ix: usize| enabled.get(ix).copied().unwrap_or(false);
    let open = |active| Open { active };
    match (popup, input) {
        (Closed, In::Open(_)) if enabled.is_empty() && !loading => (popup, None),
        (Closed, In::Open(target)) => (open(resolve(target, None, selected, enabled)), None),
        (Closed, In::Highlight(_) | In::Hover(_) | In::Commit | In::Pick(_) | In::Cancel) => {
            (popup, None)
        }
        (Open { .. }, In::Open(_)) => (popup, None),
        (Open { active }, In::Highlight(target)) => {
            (open(resolve(target, active, selected, enabled)), None)
        }
        (Open { active }, In::Hover(ix)) => (
            open(resolve(Target::Index(ix), active, selected, enabled)),
            None,
        ),
        (Open { active }, In::Commit) => (Closed, active.filter(|&ix| is_enabled(ix))),
        (Open { .. }, In::Pick(ix)) if is_enabled(ix) => (Closed, Some(ix)),
        (Open { .. }, In::Pick(_)) => (popup, None),
        (Open { .. }, In::Cancel) => (Closed, None),
    }
}

/// A list box's moves (APG listbox, React Aria's list keyboard delegate): stop at the ends, page by [`PAGE_SIZE`].
pub(crate) const LISTBOX: Rule = Rule {
    ends: Ends::Stop,
    page: PAGE_SIZE,
};

/// Where `target` puts the active option, from `from`. Disabled options are skipped; a move past either end stays.
pub(crate) fn resolve(
    target: Target,
    from: Option<usize>,
    selected: Option<usize>,
    enabled: &[bool],
) -> Option<usize> {
    let is_enabled = |ix: usize| enabled.get(ix).copied().unwrap_or(false);
    let step = |step: Step| roving::step(enabled, from, step, LISTBOX);
    match target {
        Target::Selected => selected
            .filter(|&ix| is_enabled(ix))
            .or_else(|| roving::step(enabled, None, Step::First, LISTBOX)),
        Target::First => step(Step::First),
        Target::Last => step(Step::Last),
        Target::Next => step(Step::Next),
        Target::Previous => step(Step::Previous),
        Target::PageDown => step(Step::PageDown),
        Target::PageUp => step(Step::PageUp),
        Target::Index(ix) if is_enabled(ix) => Some(ix),
        Target::Index(_) => from,
    }
}

pub(crate) use crate::type_ahead::{TypeAhead, type_ahead};

/// One line of the drawn list. Every line is one row tall (the list is a `uniform_list`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// A group's title: not an option, not focusable, not counted in the set.
    Header { title: SharedString, divider: bool },
    /// The option at this row of the list as shown.
    Option { row: usize, divider: bool },
    /// More options are on their way (gpui-kit's loading rows).
    Loading { divider: bool },
}

/// The lines for options in these groups (one entry per option shown): a group starts where the title changes,
/// with a divider above it (but not above the first line) and a header row unless the title is empty or none.
/// `loading` adds a loading line at the end.
pub(crate) fn lines(groups: &[Option<&str>], loading: bool) -> Vec<Line> {
    let mut lines = Vec::with_capacity(groups.len() + 1);
    for (row, group) in groups.iter().enumerate() {
        let starts = row > 0 && groups[row - 1] != *group;
        match group {
            Some(title) if !title.is_empty() && (row == 0 || starts) => {
                lines.push(Line::Header {
                    title: SharedString::from(title.to_string()),
                    divider: starts,
                });
                lines.push(Line::Option {
                    row,
                    divider: false,
                });
            }
            _ => lines.push(Line::Option {
                row,
                divider: starts,
            }),
        }
    }
    if loading {
        lines.push(Line::Loading {
            divider: !groups.is_empty(),
        });
    }
    lines
}

/// The line that draws option `row`.
fn line_of(lines: &[Line], row: usize) -> Option<usize> {
    lines
        .iter()
        .position(|line| matches!(line, Line::Option { row: at, .. } if *at == row))
}

/// The popup as a widget holds it: its [`ListPopup`] plus what follows from it — the reveal motion (0 closed, 1
/// open, the theme's open and close transitions), the open-popup registration, the scroll position, which follows
/// the active option on keyboard moves, and whether more options are loading.
pub(crate) struct ListSurface {
    popup: ListPopup,
    reveal: Motion<f32>,
    /// The active option's highlight: 0 → 1 by `SelectMotion::highlight` each time another option becomes active.
    highlight: Motion<f32>,
    /// The widget's transitions (the theme's with its override), from its last frame.
    pub motion: Option<SelectMotion>,
    /// Held while open, so a popover around the select knows a popup opened from inside it.
    deferred: Option<DeferredPopover>,
    pub scroll: UniformListScrollHandle,
    /// The option row to scroll into view when the list is next drawn.
    scroll_to: Option<usize>,
    /// More options are on their way: the list shows a loading row and opens even while empty.
    pub loading: bool,
    /// The trigger's bounds as last laid out: the list is as wide unless the widget sets a width, and a native menu
    /// hangs from it.
    pub trigger: Rc<Cell<Bounds<Pixels>>>,
    /// Where the list landed against its trigger, for the grow from the anchor (G9).
    pub anchored: AnchoredCell,
    /// What the widget asks the open list to show as (its `presentation`), from its last frame.
    pub presentation: OverlayPresentation,
    /// Where the open (or last opened) list shows.
    shown: ListShown,
    /// What a sheet draws the list with, from the widget's last frame.
    look: Option<SheetLook>,
}

/// What a list's sheet holds: the themed listbox, or a generic (elastic) widget's own list.
#[derive(Clone)]
pub(crate) enum SheetLook {
    /// The themed listbox, drawn with the widget's look and focus.
    Themed(Rc<(ListLook, FocusHandle)>),
    /// A generic widget's list (and its field, for a combobox): `body` is called once as the sheet opens and gives
    /// what the sheet holds on each frame (its own motion lives as long as the sheet).
    Generic {
        /// The sheet's title and the native menu's name.
        label: Option<SharedString>,
        /// Makes the sheet's content.
        body: MakeSheetBody,
    },
}

/// Makes a generic sheet's content as the sheet opens.
pub(crate) type MakeSheetBody = Rc<dyn Fn(&mut Window, &mut App) -> SheetBody>;

/// A generic sheet's content, built on every frame.
pub(crate) type SheetBody = Box<dyn Fn(&mut Window, &mut App) -> Vec<AnyElement>>;

impl SheetLook {
    fn label(&self) -> Option<SharedString> {
        match self {
            SheetLook::Themed(drawn) => drawn.0.label.clone(),
            SheetLook::Generic { label, .. } => label.clone(),
        }
    }
}

/// Where the open (or last opened) list shows: chosen as it opens ([`present`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListShown {
    /// Anchored to the trigger.
    Popover,
    /// In the bottom sheet the list opened, closed by its id (a dialog may open over it, or the app close it).
    Sheet(DialogId),
    /// In a sheet the person (a drag, the scrim, back) or the app closed: closing the list has no sheet left to close.
    SheetClosed,
    /// In the native presenter's menu, which answers once.
    Native,
}

impl ListSurface {
    pub fn new(cx: &App) -> Self {
        Self {
            popup: ListPopup::Closed,
            reveal: Motion::new(0.).with_reduce_motion(cx.theme().motion.reduce_motion),
            highlight: Motion::new(1.).with_reduce_motion(cx.theme().motion.reduce_motion),
            motion: None,
            deferred: None,
            scroll: UniformListScrollHandle::new(),
            scroll_to: None,
            loading: false,
            trigger: Rc::default(),
            anchored: AnchoredCell::default(),
            // A popover until the widget's frame says otherwise (each frame sets it, the themed and the elastic).
            presentation: OverlayPresentation::Popover,
            shown: ListShown::Popover,
            look: None,
        }
    }

    pub fn popup(&self) -> ListPopup {
        self.popup
    }

    /// Whether the open list shows in a sheet the list opened.
    pub fn in_sheet(&self) -> bool {
        self.popup.is_open() && matches!(self.shown, ListShown::Sheet(_))
    }

    /// Whether the open list hangs from its trigger (not in a sheet or a native menu).
    pub fn anchored(&self) -> bool {
        self.popup.is_open() && self.shown == ListShown::Popover
    }

    /// Whether the (opening) list shows in the native presenter's menu, which holds no focus of the list's.
    pub(crate) fn shows_native(&self) -> bool {
        self.shown == ListShown::Native
    }

    /// A generic widget's frame: where its list shows, and what a sheet holds.
    pub(crate) fn set_generic(&mut self, presentation: OverlayPresentation, look: SheetLook) {
        self.presentation = presentation;
        self.look = Some(look);
    }

    /// Whether the list is drawn: while open, and while it fades out after closing.
    pub fn is_shown(&self) -> bool {
        self.popup.is_open() || self.reveal.value() > 0.
    }

    /// The list's opacity and the highlight's strength this frame.
    pub fn sample(&mut self, window: &mut gpui::Window, cx: &mut App) -> (f32, f32) {
        (
            self.reveal.sample(window, cx),
            self.highlight.sample(window, cx),
        )
    }

    /// The transitions in force: the theme's, with the widget's override.
    pub fn motion(&self, cx: &App) -> SelectMotion {
        self.motion
            .clone()
            .unwrap_or_else(|| SelectMotion::from_theme(&cx.theme().motion))
    }

    /// Moves to `next`; a new active option is scrolled into view when `reveal` (see [`ListInput::reveals`]).
    pub fn set(&mut self, next: ListPopup, reveal: bool, cx: &mut App) {
        let motion = self.motion(cx);
        if next.is_open() && next.active().is_some() && next.active() != self.popup.active() {
            self.highlight.set(0.);
            self.highlight.to(1., motion.highlight.clone());
        }
        if next.is_open() != self.popup.is_open() {
            let (target, transition) = match next {
                ListPopup::Open { .. } => (1., motion.open.clone()),
                ListPopup::Closed => (0., motion.close.clone()),
            };
            self.reveal.to(target, transition);
            self.deferred = next
                .is_open()
                .then(|| GlobalState::register_deferred_popover(cx));
        }
        if reveal && next.active() != self.popup.active() {
            self.scroll_to = next.active();
        }
        self.popup = next;
    }
}

/// Text a key press types, if any: a printable character with no command modifier.
pub(crate) fn typed_text(keystroke: &gpui::Keystroke) -> Option<&str> {
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.platform || modifiers.function || modifiers.alt {
        return None;
    }
    keystroke
        .key_char
        .as_deref()
        .filter(|text| !text.is_empty() && text.chars().all(|ch| !ch.is_control()))
}

/// A widget state that owns a list: [`crate::SelectState`] and [`crate::ComboboxState`].
pub(crate) trait ListOwner: Sized + 'static {
    fn surface(&self) -> &ListSurface;
    fn surface_mut(&mut self) -> &mut ListSurface;
    /// The options shown, in order, with their index among all options.
    fn rows(&self) -> Vec<(usize, &SelectItem)>;
    /// The committed option's index among all options.
    fn selected(&self) -> Option<usize>;
    fn apply(&mut self, input: ListInput, window: &mut Window, cx: &mut Context<Self>);
}

/// How a select or combobox is drawn this frame.
#[derive(Clone)]
pub(crate) struct ListLook {
    pub label: Option<SharedString>,
    /// The widget's accessibility id: the list is `<id>-listbox`, each option `<id>-option-<index>`.
    pub accessibility_id: Option<SharedString>,
    pub size: ControlSize,
    pub disabled: bool,
    /// Where a press on the closed trigger opens the list.
    pub opens_on: Target,
    /// The handle the open list takes focus with, if focus moves into it (a select's does, a combobox's stays in
    /// the field).
    pub list_focus: Option<FocusHandle>,
    /// While a type-ahead search runs, the open list takes [`TYPING_CONTEXT`].
    pub typing: bool,
    /// The list's width; the trigger's when unset (gpui-kit's `menu_width`).
    pub width: Option<Pixels>,
    /// The list's tallest; the theme's `size.list_max_height` when unset (gpui-kit's `menu_max_h`).
    pub max_height: Option<Pixels>,
    pub render_item: Option<RenderItem>,
    /// What the loading row says.
    pub loading_label: SharedString,
    /// The app's part styles.
    pub styles: Rc<StyleSheet<SelectPart>>,
    /// The transitions: the theme's with the widget's override.
    pub motion: SelectMotion,
    /// What the open list shows as: by the adaptive table, or forced.
    pub presentation: OverlayPresentation,
}

/// The trigger's visible box: input-like (gpui-kit's select look) — `colors.input` outline, `colors.ring` while
/// focused or open, `colors.danger` while invalid, muted when disabled; `radius.md`; the control size's height,
/// padding and font size. `text` is the value, or the muted placeholder when `placeholder` is set; `trailing` is
/// [`trailing`]'s caret or clear button. Mirrored in right-to-left layout.
pub(crate) fn trigger_box(
    look: &ListLook,
    outline: Outline,
    states: &[State],
    text: AnyElement,
    placeholder: bool,
    trailing: AnyElement,
    cx: &App,
) -> gpui::Div {
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let metrics = size.control(look.size);
    let text_style = theme.text.control(look.size);
    let rtl = LayoutDirection::global(cx).is_rtl();
    let (background, foreground) = match look.disabled {
        true => (colors.muted, colors.muted_foreground),
        false => (colors.background, colors.foreground),
    };
    div()
        .flex()
        .when(rtl, |this| this.flex_row_reverse())
        .flex_grow(1.)
        .items_center()
        .justify_between()
        .gap(metrics.gap)
        .h(metrics.height)
        .px(metrics.padding_x)
        .rounded(radius.md)
        .border(size.border_width)
        // G21: with a ring width the lit trigger keeps its border and draws the ring outside it.
        .border_color(match (outline, theme.parts.ring.width) {
            (Outline::Lit, Some(_)) => colors.input,
            _ => outline.color(cx),
        })
        .when_some(
            theme.parts.ring.width.filter(|_| outline == Outline::Lit),
            |this, width| {
                this.shadow(ring_shadows(
                    theme.parts.ring,
                    width,
                    colors.ring,
                    colors.background,
                ))
            },
        )
        .bg(background)
        .text_color(foreground)
        .typeset(text_style, cx.text_scale_factor())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .when(rtl, |this| this.text_right())
                .when(placeholder, |this| this.text_color(colors.muted_foreground))
                .refine_style(&look.styles.resolve(SelectPart::Value, states))
                .child(text),
        )
        .child(trailing)
        .refine_style(&look.styles.resolve(SelectPart::Trigger, states))
}

/// The states a trigger is in (each flag names its state).
pub(crate) fn trigger_states(flags: [(bool, State); 4]) -> Vec<State> {
    flags
        .into_iter()
        .filter_map(|(on, state)| on.then_some(state))
        .collect()
}

/// A trigger's outline by state, strongest first: invalid, lit (focused or open), plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outline {
    Invalid,
    Lit,
    Plain,
}

impl Outline {
    pub fn new(invalid: bool, lit: bool) -> Self {
        match (invalid, lit) {
            (true, _) => Outline::Invalid,
            (false, true) => Outline::Lit,
            (false, false) => Outline::Plain,
        }
    }

    pub fn color(self, cx: &App) -> gpui::Hsla {
        let colors = cx.theme().colors;
        match self {
            Outline::Invalid => colors.danger,
            Outline::Lit => colors.ring,
            Outline::Plain => colors.input,
        }
    }
}

/// What a clear button does.
pub(crate) type ClearAction = Rc<dyn Fn(&mut Window, &mut App)>;

/// The trigger's trailing control: a ✕ button that runs `clear` (gpui-kit's `cleanable`) when given, else the ▾.
/// Both are at least the touch-target minimum wide and tall (the extra is transparent and may overhang the visible
/// box), so a finger can hit them. A press on the ✕ does not reach the trigger. The ✕'s accessibility id is
/// `<id>-clear`.
pub(crate) fn trailing(
    clear: Option<(SharedString, ClearAction)>,
    look: &ListLook,
    cx: &App,
) -> AnyElement {
    let styles = &look.styles;
    let theme = cx.theme();
    let (touch, muted) = (theme.size.min_touch_target, theme.colors.muted_foreground);
    let slot = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .min_w(touch)
        .h(touch)
        .text_color(muted)
        .debug_selector(|| "select-trailing".into());
    match clear {
        Some((label, clear)) => slot
            .id("clear")
            .role(Role::Button)
            .aria_label(label)
            .when_some(look.accessibility_id.as_ref(), |this, id| {
                this.accessibility_id(format!("{id}-clear"))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                clear(window, cx);
            })
            .child(CLEAR)
            .refine_style(&styles.resolve(SelectPart::Clear, &[]))
            .into_any_element(),
        None => slot
            .child(CARET)
            .refine_style(&styles.resolve(SelectPart::Caret, &[]))
            .into_any_element(),
    }
}

/// The trigger's hit box around `visual` and the anchored list it opens: at least the touch-target minimum tall
/// (Button's rule); a press toggles the list and focuses `focus_handle`. While shown, the themed listbox: a
/// `ListBox` node with one `ListBoxOption` per option (position and set size, selected while active, the active
/// descendant of the focused listbox), group headers, a loading row, every row at least the touch-target minimum
/// tall; only the rows in view are built (`uniform_list`), and the list scrolls (by wheel or finger) past its max
/// height. Hover moves the active option without scrolling, a click or tap picks one, a press outside closes.
pub(crate) fn anchored_list<S: ListOwner>(
    state: &Entity<S>,
    visual: gpui::Div,
    look: ListLook,
    focus_handle: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> Popup {
    let (opacity, highlight) = state.update(cx, |state, cx| {
        let surface = state.surface_mut();
        surface.motion = Some(look.motion.clone());
        surface.presentation = look.presentation;
        surface.look = Some(SheetLook::Themed(Rc::new((
            look.clone(),
            focus_handle.clone(),
        ))));
        surface.sample(window, cx)
    });
    let size = cx.theme().size;
    let read = state.read(cx);
    let open = read.surface().popup().is_open();
    let trigger_bounds = read.surface().trigger.clone();

    let trigger = div()
        .id("trigger")
        .relative()
        .flex()
        .items_center()
        .min_h(size.min_touch_target)
        .when(!look.disabled, |this| {
            let (state, focus_handle, opens_on) =
                (state.clone(), focus_handle.clone(), look.opens_on);
            this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                focus_handle.focus(window, cx);
                state.update(cx, |state, cx| {
                    // A press outside the open list has already closed it in this event.
                    if state.surface().popup().is_open() == open {
                        let input = match open {
                            true => ListInput::Cancel,
                            false => ListInput::Open(opens_on),
                        };
                        state.apply(input, window, cx);
                    }
                });
            })
        })
        .child(visual)
        // The trigger's bounds, each frame before the list is laid out: the list matches its width from the first
        // frame.
        .child({
            canvas(
                move |bounds, _, _| trigger_bounds.set(bounds),
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0()
        });
    let anchored = read.surface().anchored.clone();
    let popup = Popup::new("popup", trigger)
        .anchor(Anchor::TopLeft)
        .offset(size.overlay_offset)
        .on_position(record_anchor(&anchored, None));
    // A list in a sheet or a native menu leaves the trigger bare.
    if !read.surface().is_shown() || read.surface().shown != ListShown::Popover {
        return popup;
    }
    let list = list_body(
        state,
        &look,
        focus_handle,
        OverlaySurface::Popover,
        (opacity, highlight),
        cx,
    );
    popup.content(grow_from_anchor(
        list,
        cx.theme().parts.menu_open,
        opacity,
        &anchored,
    ))
}

/// The themed listbox of `state`'s rows (see [`anchored_list`]), for a popover (the menu surface: material, border,
/// shadow, the trigger's width, a press outside closes) or a sheet (bare and full width: the sheet is the surface).
/// `opacity` and `highlight` are this frame's reveal and highlight strength.
fn list_body<S: ListOwner>(
    state: &Entity<S>,
    look: &ListLook,
    focus_handle: &FocusHandle,
    surface: OverlaySurface,
    (opacity, highlight): (f32, f32),
    cx: &mut App,
) -> AnyElement {
    let scroll_to = state.update(cx, |state, _| state.surface_mut().scroll_to.take());
    let theme = cx.theme();
    let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
    let (menu_material, shadow) = (theme.material.menu, theme.shadow.md.clone());
    let metrics = size.control(look.size);
    let (label, small, scale) = (
        theme.text.control(look.size),
        theme.text.body_small,
        cx.text_scale_factor(),
    );
    let rtl = LayoutDirection::global(cx).is_rtl();
    let read = state.read(cx);

    let rows = read.rows();
    let (active, selected, count) = (read.surface().popup().active(), read.selected(), rows.len());
    let groups: Vec<Option<&str>> = rows.iter().map(|(_, item)| item.group.as_deref()).collect();
    let loading = read.surface().loading;
    let lines = Rc::new(lines(&groups, loading));
    if let Some(line) = scroll_to.and_then(|row| line_of(&lines, row)) {
        read.surface()
            .scroll
            .scroll_to_item(line, ScrollStrategy::Nearest);
    }
    // One row height for every line (a uniform list): two text lines when any option has a description.
    let described = rows.iter().any(|(_, item)| item.description.is_some());
    let small_font = small.size * scale;
    let row_height = size.min_touch_target.max(metrics.height)
        + if described { small_font } else { Pixels::ZERO };
    let width = look
        .width
        .unwrap_or(read.surface().trigger.get().size.width);
    let max_height = look.max_height.unwrap_or(size.list_max_height);
    let scroll = read.surface().scroll.clone();

    let draw_lines = {
        let state = state.clone();
        // A select focuses its list; a combobox keeps focus in its field (`focus_handle`).
        let descendant_of = look.list_focus.is_none().then(|| focus_handle.clone());
        let (lines, accessibility_id, render_item, loading_label, styles) = (
            lines.clone(),
            look.accessibility_id.clone(),
            look.render_item.clone(),
            look.loading_label.clone(),
            look.styles.clone(),
        );
        move |range: Range<usize>, window: &mut Window, cx: &mut App| -> Vec<AnyElement> {
            // The options these lines draw, copied out so `render_item` can borrow the app.
            let read = state.read(cx);
            let rows = read.rows();
            // (line index, line, the option it draws: index and a copy)
            type Visible = (usize, Line, Option<(usize, SelectItem)>);
            let visible: Vec<Visible> = range
                .filter_map(|ix| lines.get(ix).map(|line| (ix, line)))
                .map(|(ix, line)| {
                    let option = match line {
                        Line::Option { row, .. } => rows
                            .get(*row)
                            .map(|(item_ix, item)| (*item_ix, (*item).clone())),
                        Line::Header { .. } | Line::Loading { .. } => None,
                    };
                    (ix, line.clone(), option)
                })
                .collect();
            let theme = cx.theme();
            let (colors, size, radius) = (theme.colors, theme.size, theme.radius);
            let pill = theme.parts.pill.enabled;
            let row = |divider: bool| {
                div()
                    .flex()
                    .when(rtl, |this| this.flex_row_reverse())
                    .items_center()
                    .flex_shrink_0()
                    .gap(metrics.gap)
                    .h(row_height)
                    .px(metrics.padding_x)
                    .typeset(label, scale)
                    .when(divider, |this| {
                        this.border_t(size.border_width).border_color(colors.border)
                    })
            };
            let text = || {
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(rtl, |this| this.text_right())
            };
            let apply = |input: fn(usize) -> ListInput| {
                let state = state.clone();
                move |row: usize, window: &mut Window, cx: &mut App| {
                    state.update(cx, |state, cx| state.apply(input(row), window, cx))
                }
            };
            visible
                .into_iter()
                .map(|line| match line {
                    (ix, Line::Header { title, divider }, _) => row(divider)
                        .id(("line", ix))
                        .role(Role::Group)
                        .aria_label(title.clone())
                        .text_color(colors.muted_foreground)
                        .child(text().flex_1().child(title))
                        .refine_style(&styles.resolve(SelectPart::GroupHeader, &[]))
                        .into_any_element(),
                    (ix, Line::Loading { divider }, _) => row(divider)
                        .id(("line", ix))
                        .role(Role::ProgressIndicator)
                        .aria_label(loading_label.clone())
                        .text_color(colors.muted_foreground)
                        .child(text().flex_1().child(loading_label.clone()))
                        .refine_style(&styles.resolve(SelectPart::Loading, &[State::Busy]))
                        .into_any_element(),
                    (_, Line::Option { row: at, divider }, Some((item_ix, item))) => {
                        let is_active = active == Some(at);
                        let chosen = selected == Some(item_ix);
                        let (hover, pick) = (apply(ListInput::Hover), apply(ListInput::Pick));
                        let states: Vec<State> = [
                            (is_active, State::Selected),
                            (chosen, State::Checked),
                            (item.disabled, State::Disabled),
                        ]
                        .into_iter()
                        .filter_map(|(on, state)| on.then_some(state))
                        .collect();
                        let content =
                            match &render_item {
                                Some(render) => render(&item, window, cx),
                                None => div()
                                    .flex()
                                    .flex_col()
                                    .gap(size.border_width)
                                    .child(text().child(item.label.clone()))
                                    .when_some(item.description.clone(), |this, description| {
                                        this.child(
                                            text()
                                                .typeset(small, scale)
                                                // Rows are one height: a description is one line of its size.
                                                .line_height(relative(1.))
                                                .text_color(colors.muted_foreground)
                                                .child(description)
                                                .refine_style(&styles.resolve(
                                                    SelectPart::OptionDescription,
                                                    &states,
                                                )),
                                        )
                                    })
                                    .into_any_element(),
                            };
                        row(divider)
                            .id(("option", item_ix))
                            .role(Role::ListBoxOption)
                            .when_some(accessibility_id.as_ref(), |this, id| {
                                this.accessibility_id(format!("{id}-option-{item_ix}"))
                            })
                            .aria_label(item.label.clone())
                            .when_some(item.description.clone(), |this, description| {
                                this.aria_description(description)
                            })
                            .aria_selected(is_active)
                            .aria_position_in_set(at + 1)
                            .aria_size_of_set(count)
                            // The active option is the focus screen readers report: of the focused listbox (a
                            // select), or of the field that keeps focus (a combobox, patch 0109's claim).
                            .when(is_active, |this| match &descendant_of {
                                None => this.aria_active_descendant(),
                                Some(field) => this.aria_active_descendant_for(field),
                            })
                            .rounded(radius.sm)
                            // Row look by state: disabled, active, chosen, plain.
                            .map(|this| match (item.disabled, is_active, chosen) {
                                (true, _, _) => this.text_color(colors.muted_foreground),
                                (false, true, _) => this
                                    .bg(colors.accent.opacity(highlight))
                                    .text_color(colors.accent_foreground),
                                (false, false, true) => this.bg(colors.muted),
                                (false, false, false) => this,
                            })
                            .when(!item.disabled, |this| {
                                this.on_hover(move |hovered, window, cx| {
                                    if *hovered {
                                        hover(at, window, cx);
                                    }
                                })
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    pick(at, window, cx);
                                })
                            })
                            .map(|this| {
                                pressable(
                                    this,
                                    ("option-ink", item_ix),
                                    Some(is_active),
                                    false,
                                    window,
                                    cx,
                                )
                            })
                            .when_some(item.icon.clone(), |this, icon| {
                                this.child(
                                    div().flex_shrink_0().child(icon).refine_style(
                                        &styles.resolve(SelectPart::OptionIcon, &states),
                                    ),
                                )
                            })
                            .child(div().flex_1().min_w_0().child(content))
                            // G27: the pill on the chosen row's leading edge.
                            .when(pill && chosen, |this| {
                                this.relative().child(selection_pill(
                                    colors.primary,
                                    &styles.resolve(SelectPart::SelectionPill, &states),
                                ))
                            })
                            .when(chosen, |this| {
                                this.child(
                                    div()
                                        .flex_shrink_0()
                                        .child(CHECK)
                                        .refine_style(&styles.resolve(SelectPart::Check, &states)),
                                )
                            })
                            .map(|this| {
                                let hover: &[PointerStyle] = match item.disabled {
                                    true => &[],
                                    false => &[bare(State::Hovered, Pointer::Hover)],
                                };
                                apply_part(&styles, SelectPart::Option, this, &states, hover, None)
                            })
                            .a11y_disabled(item.disabled)
                            .into_any_element()
                    }
                    (_, Line::Option { .. }, None) => div().into_any_element(),
                })
                .collect()
        }
    };

    let list = div()
        .id("listbox")
        .role(Role::ListBox)
        // More options on their way (patch 0110): screen readers say the list is busy.
        .aria_busy(loading)
        .when_some(look.list_focus.clone(), |this, focus| {
            this.track_focus(&focus)
        })
        .when(look.typing, |this| this.key_context(TYPING_CONTEXT))
        .when_some(look.label.clone(), |this, label| this.aria_label(label))
        .when_some(look.accessibility_id.clone(), |this, id| {
            this.accessibility_id(format!("{id}-listbox"))
        })
        // The popup caps its content at the room beside the trigger: the list shrinks to it and scrolls.
        .flex()
        .flex_col()
        .min_h_0()
        .max_h(max_height)
        .overflow_hidden()
        // Surface → the list's own chrome. A sheet is the surface itself; a native menu never draws this list.
        .map(|this| match surface {
            OverlaySurface::Popover => this
                .opacity(opacity)
                .when(width > Pixels::ZERO, |this| this.w(width))
                .material(menu_material)
                .text_color(colors.surface_foreground)
                .border(size.border_width)
                .border_color(colors.border)
                .rounded(radius.lg)
                .shadow(shadow)
                .p(size.border_width)
                .refine_style(&look.styles.resolve(
                    SelectPart::Surface,
                    &trigger_states([
                        (false, State::FocusVisible),
                        (true, State::Open),
                        (loading, State::Busy),
                        (false, State::Disabled),
                    ]),
                ))
                .occlude()
                .on_mouse_down_out({
                    let state = state.clone();
                    move |_, window, cx| {
                        state.update(cx, |state, cx| state.apply(ListInput::Cancel, window, cx))
                    }
                }),
            OverlaySurface::Sheet | OverlaySurface::Native => this.w_full(),
        })
        .child(
            uniform_list("options", lines.len(), draw_lines)
                .track_scroll(&scroll)
                .with_sizing_behavior(ListSizingBehavior::Infer)
                .w_full()
                .min_h_0()
                .max_h(max_height)
                // The sheet takes a drag past the top, as from its own body (dialog.rs).
                .when(surface == OverlaySurface::Sheet, |this| {
                    this.overscroll(gpui::overscroll::Overscroll::None)
                }),
        );
    let list = div()
        .relative()
        // Shrinks with the list inside the popup's capped height (the list scrolls).
        .flex()
        .flex_col()
        .min_h_0()
        .child(list)
        .children(crate::Scrollbars::Auto.bar(
            "listbox-scrollbar",
            &scroll,
            crate::ScrollbarAxis::Vertical,
        ));
    list.into_any_element()
}

/// As the list opens or closes (`change`: was open, is open): picks where it shows and opens its sheet or native
/// menu, or closes the sheet it opened. The owner calls it from `apply` before it moves focus, so a sheet gives focus
/// back to the trigger. `native`: the widget has a native form (a select; a combobox filters as you type, which
/// native menus cannot). `header`: what a sheet shows above the list (a combobox's field, moved into it).
pub(crate) fn present<S: ListOwner>(
    owner: &mut S,
    change: (bool, bool),
    native: bool,
    header: Option<Entity<TextField>>,
    window: &mut Window,
    cx: &mut Context<S>,
) {
    let shown = match (change, owner.surface().shown) {
        ((false, true), _) => match owner.surface().presentation.resolve_for(native, window, cx) {
            OverlaySurface::Popover => ListShown::Popover,
            OverlaySurface::Sheet => match owner.surface().look.clone() {
                Some(look) => open_sheet(cx.entity(), look, header, window, cx),
                None => ListShown::Popover,
            },
            OverlaySurface::Native => {
                let rows = owner.rows();
                let chosen = owner
                    .selected()
                    .and_then(|selected| rows.iter().position(|(ix, _)| *ix == selected));
                let state = cx.entity();
                present_native_choice(
                    owner.surface().trigger.get(),
                    owner.surface().look.as_ref().and_then(SheetLook::label),
                    rows.iter()
                        .map(|(_, item)| (item.label.clone(), item.disabled))
                        .collect(),
                    chosen,
                    move |picked, window, cx| {
                        let input = match picked {
                            Some(row) => ListInput::Pick(row),
                            None => ListInput::Cancel,
                        };
                        state.update(cx, |state, cx| state.apply(input, window, cx));
                    },
                    window,
                    cx,
                );
                ListShown::Native
            }
        },
        ((true, false), ListShown::Sheet(id)) => {
            let _ = Modals::close_id(id, window, cx);
            ListShown::SheetClosed
        }
        ((true, false), shown) | ((false, false) | (true, true), shown) => shown,
    };
    owner.surface_mut().shown = shown;
}

/// Opens the bottom sheet the list shows in (the shared [`crate::adaptive::open_sheet`]): the list's label as its
/// title; the themed listbox with `header` above it, or the generic widget's own content. Without a `Root` there is
/// no sheet, and the list stays anchored. `state` is mid-update (its list is opening), so it is read only later, frame
/// by frame; `look` is its last frame's.
fn open_sheet<S: ListOwner>(
    state: Entity<S>,
    look: SheetLook,
    header: Option<Entity<TextField>>,
    window: &mut Window,
    cx: &mut App,
) -> ListShown {
    // The sheet takes focus as it opens; the field moved into it keeps it (leaving the field closes the list).
    let keep_focus = header.as_ref().map(|field| field.focus_handle(cx));
    let body: SheetBody = match &look {
        SheetLook::Themed(_) => {
            let state = state.clone();
            Box::new(move |_, cx| {
                let read = state.read(cx);
                let (drawn, highlight) = (
                    read.surface().look.clone(),
                    read.surface().highlight.value(),
                );
                let Some(SheetLook::Themed(drawn)) = drawn else {
                    return Vec::new();
                };
                let (look, focus) = &*drawn;
                let list = list_body(
                    &state,
                    look,
                    focus,
                    OverlaySurface::Sheet,
                    (1., highlight),
                    cx,
                );
                header
                    .iter()
                    .map(|field| field.clone().into_any_element())
                    .chain([list])
                    .collect()
            })
        }
        SheetLook::Generic { body, .. } => body(window, cx),
    };
    let closed = state.clone();
    let opened = crate::adaptive::open_sheet(
        look.label(),
        None,
        body,
        move |window, cx| {
            closed.update(cx, |state, cx| {
                state.surface_mut().shown = ListShown::SheetClosed;
                state.apply(ListInput::Cancel, window, cx);
            })
        },
        window,
        cx,
    );
    match opened {
        Some(id) => {
            if let Some(focus) = keep_focus {
                focus.focus(window, cx);
            }
            ListShown::Sheet(id)
        }
        None => ListShown::Popover,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ListInput::{Cancel, Commit, Highlight, Hover, Pick};
    use ListPopup::{Closed, Open};

    /// `ListInput::Open`, named apart from `ListPopup::Open`.
    const fn show(target: Target) -> ListInput {
        ListInput::Open(target)
    }

    /// Five options; the third is disabled.
    const ENABLED: [bool; 5] = [true, true, false, true, true];

    /// One row per (state, input) → (next state, commit), rejected inputs included.
    #[test]
    fn transitions() {
        let open = |active| Open {
            active: Some(active),
        };
        #[rustfmt::skip]
        type Row = (&'static str, ListPopup, ListInput, Option<usize>, ListPopup, Option<usize>);
        let rows: &[Row] = &[
            // name, state, input, selected, next, commit
            (
                "closed open selected",
                Closed,
                show(Target::Selected),
                Some(3),
                open(3),
                None,
            ),
            (
                "closed open selected, none chosen: first",
                Closed,
                show(Target::Selected),
                None,
                open(0),
                None,
            ),
            (
                "closed open selected, disabled chosen: first",
                Closed,
                show(Target::Selected),
                Some(2),
                open(0),
                None,
            ),
            (
                "closed open first (Home, Up)",
                Closed,
                show(Target::First),
                Some(3),
                open(0),
                None,
            ),
            (
                "closed open last (End)",
                Closed,
                show(Target::Last),
                None,
                open(4),
                None,
            ),
            (
                "closed open at a type-ahead match",
                Closed,
                show(Target::Index(3)),
                None,
                open(3),
                None,
            ),
            (
                "closed rejects highlight",
                Closed,
                Highlight(Target::Next),
                None,
                Closed,
                None,
            ),
            (
                "closed rejects commit",
                Closed,
                Commit,
                Some(1),
                Closed,
                None,
            ),
            ("closed rejects pick", Closed, Pick(1), None, Closed, None),
            ("closed rejects cancel", Closed, Cancel, None, Closed, None),
            (
                "open rejects open",
                open(1),
                show(Target::First),
                None,
                open(1),
                None,
            ),
            (
                "open next skips disabled",
                open(1),
                Highlight(Target::Next),
                None,
                open(3),
                None,
            ),
            (
                "open previous skips disabled",
                open(3),
                Highlight(Target::Previous),
                None,
                open(1),
                None,
            ),
            (
                "open next stops at the end",
                open(4),
                Highlight(Target::Next),
                None,
                open(4),
                None,
            ),
            (
                "open previous stops at the start",
                open(0),
                Highlight(Target::Previous),
                None,
                open(0),
                None,
            ),
            (
                "open home",
                open(3),
                Highlight(Target::First),
                None,
                open(0),
                None,
            ),
            (
                "open end",
                open(0),
                Highlight(Target::Last),
                None,
                open(4),
                None,
            ),
            (
                "open page down: to the last",
                open(0),
                Highlight(Target::PageDown),
                None,
                open(4),
                None,
            ),
            (
                "open page up: to the first",
                open(4),
                Highlight(Target::PageUp),
                None,
                open(0),
                None,
            ),
            (
                "open hover a disabled option: rejected",
                open(1),
                Highlight(Target::Index(2)),
                None,
                open(1),
                None,
            ),
            (
                "open hover an option",
                open(1),
                Highlight(Target::Index(4)),
                None,
                open(4),
                None,
            ),
            ("open commit", open(3), Commit, Some(0), Closed, Some(3)),
            (
                "open commit, nothing active",
                Open { active: None },
                Commit,
                Some(0),
                Closed,
                None,
            ),
            ("open pick", open(0), Pick(4), None, Closed, Some(4)),
            (
                "open pick a disabled option: rejected",
                open(0),
                Pick(2),
                None,
                open(0),
                None,
            ),
            ("open cancel", open(3), Cancel, Some(0), Closed, None),
            ("closed rejects hover", Closed, Hover(1), None, Closed, None),
            (
                "open hover an option",
                open(1),
                Hover(4),
                None,
                open(4),
                None,
            ),
            (
                "open hover a disabled option: rejected",
                open(1),
                Hover(2),
                None,
                open(1),
                None,
            ),
        ];
        for (name, state, input, selected, next, commit) in rows {
            assert_eq!(
                transition(*state, *input, *selected, &ENABLED, false),
                (*next, *commit),
                "{name}"
            );
        }
    }

    /// An empty list does not open (React Aria's `allowsEmptyCollection` false) unless more options are loading;
    /// open and loading, keys and Enter do nothing but close.
    #[test]
    fn an_empty_list() {
        let open = Open { active: None };
        #[rustfmt::skip]
        type Row = (&'static str, bool, ListPopup, ListInput, ListPopup, Option<usize>);
        let rows: &[Row] = &[
            // name, loading, state, input, next, commit
            (
                "does not open",
                false,
                Closed,
                show(Target::Selected),
                Closed,
                None,
            ),
            (
                "opens with nothing active while loading",
                true,
                Closed,
                show(Target::Selected),
                open,
                None,
            ),
            (
                "next stays",
                true,
                open,
                Highlight(Target::Next),
                open,
                None,
            ),
            ("end stays", true, open, Highlight(Target::Last), open, None),
            ("enter closes", true, open, Commit, Closed, None),
            ("pick is rejected", true, open, Pick(0), open, None),
        ];
        for (name, loading, state, input, next, commit) in rows {
            assert_eq!(
                transition(*state, *input, Some(0), &[], *loading),
                (*next, *commit),
                "{name}"
            );
        }
    }

    /// Hover moves the active option without scrolling; every other input scrolls it into view.
    #[test]
    fn only_hover_keeps_the_scroll() {
        let rows = [
            ("hover", ListInput::Hover(1), false),
            ("highlight", Highlight(Target::Next), true),
            ("open", show(Target::Selected), true),
            ("commit", Commit, true),
        ];
        for (name, input, reveals) in rows {
            assert_eq!(input.reveals(), reveals, "{name}");
        }
    }

    /// Groups (gpui-kit's `SelectGroup`): a header where a titled group starts, a divider above every group but the
    /// first, none for options without a group; the loading row last.
    #[test]
    fn lines_rows() {
        let header = |title: &str, divider| Line::Header {
            title: SharedString::from(title.to_string()),
            divider,
        };
        let option = |row, divider| Line::Option { row, divider };
        #[rustfmt::skip]
        type Row = (&'static str, Vec<Option<&'static str>>, bool, Vec<Line>);
        let rows: Vec<Row> = vec![
            (
                "no groups",
                vec![None, None],
                false,
                vec![option(0, false), option(1, false)],
            ),
            (
                "one group",
                vec![Some("Fruit"), Some("Fruit")],
                false,
                vec![header("Fruit", false), option(0, false), option(1, false)],
            ),
            (
                "two groups",
                vec![Some("Fruit"), Some("Veg")],
                false,
                vec![
                    header("Fruit", false),
                    option(0, false),
                    header("Veg", true),
                    option(1, false),
                ],
            ),
            (
                "an untitled group: a divider only",
                vec![Some("Fruit"), Some("")],
                false,
                vec![header("Fruit", false), option(0, false), option(1, true)],
            ),
            (
                "ungrouped after a group",
                vec![Some("Fruit"), None],
                false,
                vec![header("Fruit", false), option(0, false), option(1, true)],
            ),
            (
                "loading",
                vec![None],
                true,
                vec![option(0, false), Line::Loading { divider: true }],
            ),
            (
                "loading, nothing yet",
                vec![],
                true,
                vec![Line::Loading { divider: false }],
            ),
        ];
        for (name, groups, loading, expected) in rows {
            assert_eq!(lines(&groups, loading), expected, "{name}");
        }
        let two = lines(&[Some("Fruit"), Some("Veg")], false);
        assert_eq!(line_of(&two, 1), Some(3), "option 1 is the fourth line");
    }

    /// Page Down and Page Up move ten enabled options, or to the end.
    #[test]
    fn pages_move_ten_options() {
        let enabled = [true; 25];
        let rows = [
            ("down from 0", Target::PageDown, 0, 10),
            ("down from 20", Target::PageDown, 20, 24),
            ("up from 24", Target::PageUp, 24, 14),
            ("up from 5", Target::PageUp, 5, 0),
        ];
        for (name, target, from, to) in rows {
            assert_eq!(
                resolve(target, Some(from), None, &enabled),
                Some(to),
                "{name}"
            );
        }
    }

    /// The combobox filters: `contains` (the default, gpui-kit's) and `starts_with` (APG's example).
    #[test]
    fn autocomplete_filters() {
        let items = ["Rust", "Ruby", "Python", "rust-analyzer", "Crystal"].map(SelectItem::new);
        type Filter = fn(&SelectItem, &str) -> bool;
        #[rustfmt::skip]
        let rows: [(&str, Filter, &str, &[usize]); 7] = [
            ("contains: empty query, everything", contains, "", &[0, 1, 2, 3, 4]),
            ("contains: any case, anywhere", contains, "RU", &[0, 1, 3]),
            ("contains: inside a word", contains, "yst", &[4]),
            ("contains: no match", contains, "go", &[]),
            ("starts with: prefix, any case", starts_with, "ru", &[0, 1, 3]),
            ("starts with: not inside a word", starts_with, "yst", &[]),
            ("starts with: longer prefix", starts_with, "rust", &[0, 3]),
        ];
        for (name, filter, query, found) in rows {
            assert_eq!(matches(&items, query, &filter), found, "{name}");
        }
    }
}
