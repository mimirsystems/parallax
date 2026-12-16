// Keyboard and selection after adobe/react-spectrum packages/@react-aria/gridlist (useGridList) and
// packages/@react-stately/selection (single and multiple selection, Space toggles, Enter acts, Home/End/Page keys).
// Copyright 2020 Adobe. Apache-2.0, see third_party/react-aria/LICENSE. React Native's `SectionList` (rows per
// section, sticky section headers) is the behaviour reference only, no code. Virtualization is GPUI's `list`
// (variable heights), as gpui-kit crates/base/src/virtual_list.rs builds on GPUI's lists (reference, not ported).
//
// Changed: focus stays on the list and the highlighted row is its active descendant (patch 0109), as a listbox, so a
// virtualized row scrolled out of view never holds focus. Dropped: React Aria's focus-follows-row, typeahead,
// Shift+arrow range selection and drag and drop (docs/widgets-lists.md, Parity).

//! A long list: rows in sections drawn only while visible, sticky section headers, single or multiple selection,
//! the keyboard of a listbox, pull to refresh and swipe actions on its rows. See docs/widgets-lists.md.

use crate::i18n::{Text, text};
use std::{borrow::Cow, collections::BTreeSet, rc::Rc};

use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, ListAlignment,
    ParentElement as _, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Task, Window, actions, deferred, div,
    list, prelude::FluentBuilder as _, px,
};

use web_time::Instant;

use crate::{
    ActiveTheme as _, ListRow, ListStyle, ScrollViewPart, ScrollbarAxis, Scrollbars, Separators,
    StyleSheet, StyledExt as _,
    actions::{
        Confirm, SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp, SelectUp,
    },
    menu::ShowContextMenu,
    part_draw::ring_style,
    part_style::{apply_part, ring_and_press},
    refresh::RefreshInput,
    reorder::{
        MoveRowDown, MoveRowUp, OnReorder, ReorderState, RowReorder, Shift, drag_layer, edge_scroll,
    },
    roving::{self, Step},
    scroll_view::{
        IndicatorSlot, Refresh, RefreshHandler, Refresher, ScrollViewMotion, indicator, pull_layer,
    },
    select_list::LISTBOX,
    type_ahead::{GRID_LIST_TIMEOUT, TypeAhead, type_ahead},
};

actions!(
    virtual_list,
    [
        /// Selects every row of a multiple-selection list (Ctrl+A / Cmd+A).
        SelectAll
    ]
);

/// Moves the highlight and extends the selection from its anchor to the new row (Shift with an arrow, Page, Home or
/// End in a multiple-selection list; React Stately's `extendSelection`).
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = virtual_list, no_json)]
pub struct ExtendSelection {
    to: Move,
}

const CONTEXT: &str = "VirtualList";

/// A virtual list's keys (React Aria's `useGridList` / `useSelectableList`): arrows move the highlight, Home/End and
/// Page Up/Down jump, Space selects (toggles in a multiple-selection list), Enter acts on the row, Ctrl/Cmd+A
/// selects all, Shift with a moving key extends the selection, typed letters find a row, F5 or Ctrl/Cmd+R refreshes.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("pageup", SelectPageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
        KeyBinding::new("space", Confirm { secondary: true }, Some(CONTEXT)),
        KeyBinding::new("alt-up", MoveRowUp, Some(CONTEXT)),
        KeyBinding::new("alt-down", MoveRowDown, Some(CONTEXT)),
        KeyBinding::new("shift-up", ExtendSelection { to: Move::Up }, Some(CONTEXT)),
        KeyBinding::new(
            "shift-down",
            ExtendSelection { to: Move::Down },
            Some(CONTEXT),
        ),
        KeyBinding::new(
            "shift-pageup",
            ExtendSelection { to: Move::PageUp },
            Some(CONTEXT),
        ),
        KeyBinding::new(
            "shift-pagedown",
            ExtendSelection { to: Move::PageDown },
            Some(CONTEXT),
        ),
        KeyBinding::new(
            "shift-home",
            ExtendSelection { to: Move::First },
            Some(CONTEXT),
        ),
        KeyBinding::new(
            "shift-end",
            ExtendSelection { to: Move::Last },
            Some(CONTEXT),
        ),
        KeyBinding::new("ctrl-a", SelectAll, Some(CONTEXT)),
        KeyBinding::new("cmd-a", SelectAll, Some(CONTEXT)),
        KeyBinding::new("shift-f10", ShowContextMenu, Some(CONTEXT)),
        KeyBinding::new("menu", ShowContextMenu, Some(CONTEXT)),
        KeyBinding::new("f5", Refresh, Some(CONTEXT)),
        KeyBinding::new("ctrl-r", Refresh, Some(CONTEXT)),
        KeyBinding::new("cmd-r", Refresh, Some(CONTEXT)),
    ]);
}

/// A row by its section and its place in the section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowIndex {
    /// The section, from 0.
    pub section: usize,
    /// The row's place in its section, from 0.
    pub row: usize,
}

impl RowIndex {
    /// Row `row` of section `section`.
    pub fn new(section: usize, row: usize) -> Self {
        Self { section, row }
    }
}

/// How many rows can be chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMode {
    /// Rows are acted on, never chosen.
    None,
    /// One row at a time; choosing another replaces it.
    Single,
    /// Any number; Space and a click toggle a row.
    Multiple,
}

/// What a virtual list tells the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum VirtualListEvent {
    /// The row was clicked, tapped or had Enter pressed on it (React Aria's `onAction`).
    Activate(RowIndex),
    /// The chosen rows changed; read them with [`VirtualListState::selected`].
    SelectionChange,
}

/// One drawn item: a section's header or a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Header(usize),
    Row(RowIndex),
}

/// The sections' layout: rows per section and whether each section starts with a header item. Pure, so the item
/// arithmetic is tested without a window.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Layout {
    rows: Vec<usize>,
    headers: bool,
}

impl Layout {
    fn header_items(&self) -> usize {
        usize::from(self.headers)
    }

    fn len(&self) -> usize {
        self.rows
            .iter()
            .map(|rows| rows + self.header_items())
            .sum()
    }

    /// The item at flat index `index`.
    fn item(&self, mut index: usize) -> Option<Item> {
        for (section, &rows) in self.rows.iter().enumerate() {
            match (self.headers, index) {
                (true, 0) => return Some(Item::Header(section)),
                (true, _) => index -= 1,
                (false, _) => {}
            }
            if index < rows {
                return Some(Item::Row(RowIndex::new(section, index)));
            }
            index -= rows;
        }
        None
    }

    /// The flat index of `item`.
    fn index(&self, item: Item) -> Option<usize> {
        let (section, offset) = match item {
            Item::Header(section) if self.headers => (section, 0),
            Item::Header(_) => return None,
            Item::Row(row) if row.row < *self.rows.get(row.section)? => {
                (row.section, self.header_items() + row.row)
            }
            Item::Row(_) => return None,
        };
        let before: usize = self.rows[..section]
            .iter()
            .map(|rows| rows + self.header_items())
            .sum();
        Some(before + offset)
    }

    /// Every row, in order.
    fn rows(&self) -> impl Iterator<Item = RowIndex> + '_ {
        self.rows
            .iter()
            .enumerate()
            .flat_map(|(section, &rows)| (0..rows).map(move |row| RowIndex::new(section, row)))
    }

    /// The rows from `a` to `b`, both included, in list order whichever comes first (React Stately's
    /// `getKeyRange`).
    fn range(&self, a: RowIndex, b: RowIndex) -> Vec<RowIndex> {
        let (low, high) = (a.min(b), a.max(b));
        // Only the sections between the ends: a Shift range never walks the whole list.
        self.rows
            .iter()
            .enumerate()
            .take(high.section.saturating_add(1))
            .skip(low.section)
            .flat_map(|(section, &rows)| {
                let first = match section == low.section {
                    true => low.row,
                    false => 0,
                };
                let end = match section == high.section {
                    true => high.row.saturating_add(1).min(rows),
                    false => rows,
                };
                (first..end).map(move |row| RowIndex::new(section, row))
            })
            .collect()
    }

    /// Type-to-find: the row `search` lands on from `from`, by the one type-ahead rule (React Aria's
    /// `getKeyForSearch` searches from the focused key, then from the start; a repeated letter cycles, as APG).
    fn find(
        &self,
        search: &str,
        from: Option<RowIndex>,
        text: &dyn Fn(RowIndex) -> SharedString,
    ) -> Option<RowIndex> {
        let rows: Vec<RowIndex> = self.rows().collect();
        let texts: Vec<SharedString> = rows.iter().map(|row| text(*row)).collect();
        let labels: Vec<(&str, bool)> = texts.iter().map(|text| (text.as_ref(), true)).collect();
        let from = from.and_then(|from| rows.iter().position(|row| *row == from));
        type_ahead(&labels, search, from).map(|ix| rows[ix])
    }

    /// Where a key moves the highlight from `from` (none: nothing highlighted yet).
    fn moved(&self, from: Option<RowIndex>, key: Move) -> Option<RowIndex> {
        let rows: Vec<RowIndex> = self.rows().collect();
        let at = from.and_then(|from| rows.iter().position(|row| *row == from));
        // Key → move: a list box's (React Aria's keyboard delegate: arrows stop at the ends, pages move ten).
        let step = match key {
            Move::Up => Step::Previous,
            Move::Down => Step::Next,
            Move::PageUp => Step::PageUp,
            Move::PageDown => Step::PageDown,
            Move::First => Step::First,
            Move::Last => Step::Last,
        };
        roving::step(&vec![true; rows.len()], at, step, LISTBOX).map(|to| rows[to])
    }
}

/// A key that moves the highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
}

/// Where row `row` sits after the row at `from` moved to `to` (the ones between close up or make room).
fn moved_index(row: usize, from: usize, to: usize) -> usize {
    match (row == from, from < to) {
        (true, _) => to,
        (false, true) if row > from && row <= to => row - 1,
        (false, false) if row >= to && row < from => row + 1,
        (false, _) => row,
    }
}

/// Alt+Up / Alt+Down on the list: moves the highlighted row within its section.
fn move_active(
    state: &Entity<VirtualListState>,
    reorders: &[(Entity<ReorderState>, OnReorder)],
    by: isize,
    window: &mut Window,
    cx: &mut App,
) {
    let (active, layout) = {
        let state = state.read(cx);
        (state.active, state.layout.clone())
    };
    let Some(active) = active else { return };
    let to = active
        .row
        .checked_add_signed(by)
        .filter(|to| *to < layout.rows.get(active.section).copied().unwrap_or(0));
    if let (Some(to), Some((_, on_reorder))) = (to, reorders.get(active.section)) {
        on_reorder(active.row, to, window, cx);
    }
}

/// The chosen rows after extending from `anchor` to `to`, the last extension having reached `current` (React
/// Stately's `extendSelection`: the old anchor..current range goes, the anchor..to range comes).
fn extend(
    layout: &Layout,
    selected: &BTreeSet<RowIndex>,
    anchor: RowIndex,
    current: RowIndex,
    to: RowIndex,
) -> BTreeSet<RowIndex> {
    let mut next = selected.clone();
    for row in layout.range(anchor, current) {
        next.remove(&row);
    }
    next.extend(layout.range(anchor, to));
    next
}

/// The chosen rows after the user chose `row` in `mode` (React Stately's `select` / `toggleSelection`).
fn choose(mode: SelectionMode, selected: &BTreeSet<RowIndex>, row: RowIndex) -> BTreeSet<RowIndex> {
    match mode {
        SelectionMode::None => selected.clone(),
        SelectionMode::Single => BTreeSet::from([row]),
        SelectionMode::Multiple => {
            let mut next = selected.clone();
            if !next.remove(&row) {
                next.insert(row);
            }
            next
        }
    }
}

/// The chosen rows. `All` (Select All) names no row, so choosing everything costs nothing on a list of any length
/// and stays everything when rows are added.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Selection {
    Rows(BTreeSet<RowIndex>),
    All,
}

impl Selection {
    fn contains(&self, layout: &Layout, row: RowIndex) -> bool {
        match self {
            Selection::Rows(rows) => rows.contains(&row),
            Selection::All => layout.index(Item::Row(row)).is_some(),
        }
    }

    /// The chosen rows one by one, for an edit that takes rows out (React Stately also lists every key when a
    /// toggle or a Shift range edits an "all" selection; rare, so `All` is only spelt out then).
    fn listed(&self, layout: &Layout) -> Cow<'_, BTreeSet<RowIndex>> {
        match self {
            Selection::Rows(rows) => Cow::Borrowed(rows),
            Selection::All => Cow::Owned(layout.rows().collect()),
        }
    }
}

/// A virtual list's state, owned by the app: rows per section, selection, the keyboard highlight, the scroll
/// position and the pull to refresh.
pub struct VirtualListState {
    focus: FocusHandle,
    /// Lent to the highlighted row, so Shift+F10 on the list opens that row's context menu (its swipe actions).
    row_focus: FocusHandle,
    list: gpui::ListState,
    layout: Layout,
    mode: SelectionMode,
    selected: Selection,
    active: Option<RowIndex>,
    /// Where a Shift range starts (the last row chosen without Shift) and where it last reached.
    anchor: Option<RowIndex>,
    current: Option<RowIndex>,
    type_select: TypeAhead,
    refresher: Entity<Refresher>,
    /// One reorder drag per section (rows move within their section).
    reorders: Vec<Entity<ReorderState>>,
}

impl EventEmitter<VirtualListEvent> for VirtualListState {}

impl Focusable for VirtualListState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl VirtualListState {
    /// A list of sections with `rows` rows each, no headers, no selection.
    pub fn new(rows: impl IntoIterator<Item = usize>, cx: &mut Context<Self>) -> Self {
        let layout = Layout {
            rows: rows.into_iter().collect(),
            headers: false,
        };
        let tokens = cx.theme().motion.clone();
        Self {
            focus: cx.focus_handle().tab_stop(true),
            row_focus: cx.focus_handle(),
            list: gpui::ListState::new(layout.len(), ListAlignment::Top, px(200.)),
            layout,
            mode: SelectionMode::None,
            selected: Selection::Rows(BTreeSet::new()),
            active: None,
            anchor: None,
            current: None,
            type_select: TypeAhead::Idle,
            refresher: cx.new(|_| Refresher::new(&tokens)),
            reorders: Vec::new(),
        }
    }

    /// Starts each section with a header item (drawn by [`VirtualList::header`]).
    pub fn with_headers(mut self, headers: bool) -> Self {
        self.layout.headers = headers;
        self.list.reset(self.layout.len());
        self
    }

    /// How rows are chosen: not at all, one at a time or many.
    pub fn selection_mode(mut self, mode: SelectionMode) -> Self {
        self.mode = mode;
        self
    }

    /// Replaces the row counts (data changed); keeps the chosen rows that still exist.
    pub fn set_rows(&mut self, rows: impl IntoIterator<Item = usize>, cx: &mut Context<Self>) {
        let rows: Vec<usize> = rows.into_iter().collect();
        if rows != self.layout.rows {
            // New data: a Shift range starts over from the next chosen row.
            (self.anchor, self.current) = (None, None);
        }
        self.layout.rows = rows;
        self.list.reset(self.layout.len());
        let layout = self.layout.clone();
        let exists = |row: &RowIndex| layout.index(Item::Row(*row)).is_some();
        match &mut self.selected {
            Selection::Rows(rows) => rows.retain(exists),
            // Everything is still everything, whatever rows came or went.
            Selection::All => {}
        }
        self.active = self.active.filter(exists);
        cx.notify();
    }

    /// Adds `count` rows at the end of the last section (a feed's next page). The rows above keep their measured
    /// heights and the list its scroll position, which [`set_rows`](Self::set_rows) starts over.
    pub fn push_rows(&mut self, count: usize, cx: &mut Context<Self>) {
        let end = self.layout.len();
        match self.layout.rows.last_mut() {
            Some(last) => *last += count,
            None => self.layout.rows.push(count),
        }
        self.list.splice(end..end, self.layout.len() - end);
        cx.notify();
    }

    /// The chosen rows, in order.
    pub fn selected(&self) -> impl Iterator<Item = RowIndex> + '_ {
        let rows: Box<dyn Iterator<Item = RowIndex> + '_> = match &self.selected {
            Selection::Rows(rows) => Box::new(rows.iter().copied()),
            Selection::All => Box::new(self.layout.rows()),
        };
        rows
    }

    /// Whether `row` is chosen.
    pub fn is_selected(&self, row: RowIndex) -> bool {
        self.selected.contains(&self.layout, row)
    }

    /// Sets the chosen rows (no event).
    pub fn set_selected(
        &mut self,
        rows: impl IntoIterator<Item = RowIndex>,
        cx: &mut Context<Self>,
    ) {
        self.selected = Selection::Rows(rows.into_iter().collect());
        cx.notify();
    }

    /// The keyboard-highlighted row.
    pub fn active(&self) -> Option<RowIndex> {
        self.active
    }

    /// Scrolls so `row` shows.
    pub fn scroll_to(&self, row: RowIndex) {
        if let Some(index) = self.layout.index(Item::Row(row)) {
            self.list.scroll_to_reveal_item(index);
        }
    }

    fn highlight(&mut self, row: Option<RowIndex>, cx: &mut Context<Self>) {
        self.active = row;
        if let Some(row) = row {
            self.scroll_to(row);
        }
        cx.notify();
    }

    fn move_highlight(&mut self, key: Move, cx: &mut Context<Self>) {
        let to = self.layout.moved(self.active, key);
        self.highlight(to, cx);
    }

    /// The user chose `row` (a click, a tap, Space; `activate`: a click or Enter also acts on it).
    fn pick(&mut self, row: RowIndex, activate: bool, cx: &mut Context<Self>) {
        self.active = Some(row);
        (self.anchor, self.current) = (Some(row), Some(row));
        // Compared as rows: an edit that leaves `All`'s rows as they are changes nothing (and `All` stays `All`).
        let selected = self.selected.listed(&self.layout);
        let next = choose(self.mode, &selected, row);
        if next != *selected {
            drop(selected);
            self.selected = Selection::Rows(next);
            cx.emit(VirtualListEvent::SelectionChange);
        }
        if activate {
            cx.emit(VirtualListEvent::Activate(row));
        }
        cx.notify();
    }

    /// Shift with a key or a click: highlight `to` and, in a multiple-selection list, choose the rows from the
    /// anchor to it (in a single-selection list, choose `to`).
    fn extend_to(&mut self, to: RowIndex, cx: &mut Context<Self>) {
        let selected = self.selected.listed(&self.layout);
        let next = match (self.mode, self.anchor, self.current) {
            (SelectionMode::Multiple, Some(anchor), Some(current)) => {
                extend(&self.layout, &selected, anchor, current, to)
            }
            (SelectionMode::Multiple, _, _) => extend(&self.layout, &selected, to, to, to),
            (SelectionMode::Single | SelectionMode::None, _, _) => choose(self.mode, &selected, to),
        };
        // Compared as rows, as in `pick`.
        let changed = next != *selected;
        drop(selected);
        self.anchor = self.anchor.or(Some(to));
        self.current = Some(to);
        self.highlight(Some(to), cx);
        if changed {
            self.selected = Selection::Rows(next);
            cx.emit(VirtualListEvent::SelectionChange);
        }
    }

    fn extend_by(&mut self, key: Move, cx: &mut Context<Self>) {
        if let Some(to) = self.layout.moved(self.active, key) {
            self.extend_to(to, cx);
        }
    }

    /// Type-to-find: the search after `text` typed at `now`, and the first row (from the highlighted one) whose
    /// text starts with it.
    fn type_to_find(
        &self,
        text: &str,
        now: Instant,
        rows: &dyn Fn(RowIndex) -> SharedString,
    ) -> (TypeAhead, Option<RowIndex>) {
        let mut search = self.type_select.clone();
        let row = self
            .layout
            .find(search.push(text, now, GRID_LIST_TIMEOUT), self.active, rows);
        (search, row)
    }

    /// Keeps the search and highlights the row it found.
    fn found(&mut self, search: TypeAhead, row: Option<RowIndex>, cx: &mut Context<Self>) {
        self.type_select = search;
        if row.is_some() {
            self.highlight(row, cx);
        }
    }

    /// After the app moved `from` to `to`: the highlight and the chosen rows follow the moved row, the moved rows are
    /// measured again.
    fn moved(&mut self, from: RowIndex, to: RowIndex, cx: &mut Context<Self>) {
        let follow = |row: RowIndex| match row.section == from.section {
            false => row,
            true => RowIndex::new(row.section, moved_index(row.row, from.row, to.row)),
        };
        self.active = self.active.map(follow);
        (self.anchor, self.current) = (self.anchor.map(follow), self.current.map(follow));
        match &mut self.selected {
            Selection::Rows(rows) => *rows = rows.iter().copied().map(follow).collect(),
            // A reorder keeps every row, so everything stays everything.
            Selection::All => {}
        }
        if let (Some(a), Some(b)) = (
            self.layout.index(Item::Row(from)),
            self.layout.index(Item::Row(to)),
        ) {
            self.list.remeasure_items(a.min(b)..a.max(b) + 1);
        }
        cx.notify();
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        if self.mode != SelectionMode::Multiple {
            return;
        }
        // Already everything (a full set of rows counts): no event. The length check keeps this off the rows.
        let everything = match &self.selected {
            Selection::All => true,
            Selection::Rows(rows) => {
                rows.len() >= self.layout.rows.iter().sum()
                    && self.layout.rows().all(|row| rows.contains(&row))
            }
        };
        self.selected = Selection::All;
        if !everything {
            cx.emit(VirtualListEvent::SelectionChange);
            cx.notify();
        }
    }

    /// Whether the list shows its first item from the top (where a pull to refresh starts).
    fn at_top(&self) -> bool {
        let top = self.list.logical_scroll_top();
        top.item_ix == 0 && top.offset_in_item <= px(0.)
    }

    /// The section whose header sticks at the top: the one the first visible item belongs to, once its own header
    /// has scrolled away.
    fn sticky_section(&self) -> Option<usize> {
        let top = self.list.logical_scroll_top();
        match self.layout.item(top.item_ix)? {
            Item::Header(_) if top.offset_in_item <= px(0.) => None,
            Item::Header(section) | Item::Row(RowIndex { section, .. }) => Some(section),
        }
    }
}

type RowBuilder = Rc<dyn Fn(RowIndex, &mut Window, &mut App) -> ListRow>;
type ItemBuilder = Rc<dyn Fn(RowIndex, &mut Window, &mut App) -> AnyElement>;

/// How the list builds its rows: not yet, as list rows (a listbox's options: the highlight, selection, separators,
/// swipe actions), or as the app's own elements (a feed: posts, cards).
#[derive(Clone)]
enum Rows {
    Unset,
    List(RowBuilder),
    Feed(ItemBuilder),
}
type HeaderBuilder = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;
type TextValue = Rc<dyn Fn(RowIndex, &App) -> SharedString>;
type OnRowReorder = Rc<dyn Fn(RowIndex, RowIndex, &mut Window, &mut App)>;

/// A long list drawn from a [`VirtualListState`]: only visible rows are built (`row` is called for each), section
/// headers stick at the top, and with [`on_refresh`](Self::on_refresh) it pulls to refresh. The list is one Tab
/// stop (a listbox); arrows move its highlight.
///
/// ```ignore
/// VirtualList::new("inbox", &inbox)
///     .row(move |ix, _, _| ListRow::new(ix.row).title(mail[ix.row].subject.clone()))
///     .on_refresh(|_, cx| cx.spawn(async move |cx| fetch(cx).await))
/// ```
#[derive(IntoElement)]
pub struct VirtualList {
    id: ElementId,
    state: Entity<VirtualListState>,
    style: StyleRefinement,
    parts: StyleSheet<ScrollViewPart>,
    motion: Option<crate::Customize<ScrollViewMotion>>,
    rows: Rows,
    header: Option<HeaderBuilder>,
    text_value: Option<TextValue>,
    on_reorder: Option<OnRowReorder>,
    move_labels: [SharedString; 2],
    scrollbars: Scrollbars,
    sticky: bool,
    list_style: ListStyle,
    separators: Separators,
    refresh: Option<RefreshHandler>,
    indicator: Option<IndicatorSlot>,
    label: Option<SharedString>,
    refresh_label: SharedString,
    accessibility_id: Option<SharedString>,
    track: Option<ScrollHandle>,
}

impl VirtualList {
    /// A list showing `state`'s rows; `id` keys its element.
    pub fn new(id: impl Into<ElementId>, state: &Entity<VirtualListState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            rows: Rows::Unset,
            header: None,
            text_value: None,
            on_reorder: None,
            move_labels: ["Move up".into(), "Move down".into()],
            scrollbars: Scrollbars::Auto,
            sticky: true,
            list_style: ListStyle::Plain,
            separators: Separators::Inset,
            refresh: None,
            indicator: None,
            label: None,
            refresh_label: text(Text::Refresh).into(),
            accessibility_id: None,
            track: None,
        }
    }

    /// Mirrors the list's scroll offset into `handle` as it scrolls, for what reads a GPUI scroll handle (a tab bar's
    /// `hide_on_scroll`, an app bar's `scroll`, parallax-style's `scroll_value`). GPUI's list keeps its offset in its
    /// own state, not a handle, so only the offset is mirrored: the handle's bounds and max offset stay zero.
    pub fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.track = Some(handle.clone());
        self
    }

    /// Builds the row at an index; called only for rows on screen. Its id must be unique in the list.
    pub fn row(
        mut self,
        build: impl Fn(RowIndex, &mut Window, &mut App) -> ListRow + 'static,
    ) -> Self {
        self.rows = Rows::List(Rc::new(build));
        self
    }

    /// Builds the row at an index as the app's own element instead of a [`ListRow`]; called only for rows on screen.
    /// For a feed of posts or cards, which are read rather than chosen: the list is then ARIA's `feed` (its rows are
    /// the app's articles), with no highlight, selection, separators or swipe actions; arrows still move from row to
    /// row, scrolling each into view. Replaces [`row`](Self::row).
    pub fn item(
        mut self,
        build: impl Fn(RowIndex, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.rows = Rows::Feed(Rc::new(build));
        self
    }

    /// A row's text for type-to-find (React Aria's `textValue`): typed letters move the highlight to the next row
    /// whose text starts with them. Without it, typing finds nothing.
    pub fn text_value(mut self, text: impl Fn(RowIndex, &App) -> SharedString + 'static) -> Self {
        self.text_value = Some(Rc::new(text));
        self
    }

    /// Makes rows reorderable within their section: a grip on each (mouse or finger; the list scrolls near its
    /// edges), Alt+Up / Alt+Down (Option on a Mac) on the highlighted row, and screen-reader "Move up" / "Move down"
    /// actions. `on_reorder(from, to)` says where the row ends up; the app moves its data (row counts stay).
    pub fn on_reorder(
        mut self,
        on_reorder: impl Fn(RowIndex, RowIndex, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(on_reorder));
        self
    }

    /// Whether it shows a scrollbar (default by pointer type).
    pub fn scrollbar(mut self, scrollbars: Scrollbars) -> Self {
        self.scrollbars = scrollbars;
        self
    }

    /// The screen reader's move actions' names (default "Move up", "Move down").
    pub fn move_labels(
        mut self,
        up: impl Into<SharedString>,
        down: impl Into<SharedString>,
    ) -> Self {
        self.move_labels = [up.into(), down.into()];
        self
    }

    /// Builds a section's header (the state needs [`VirtualListState::with_headers`]).
    pub fn header(
        mut self,
        build: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.header = Some(Rc::new(build));
        self
    }

    /// Whether a section's header sticks at the top while its rows scroll (default on, as `SectionList` on iOS).
    pub fn sticky_headers(mut self, sticky: bool) -> Self {
        self.sticky = sticky;
        self
    }

    /// Plain, grouped or inset grouped (default plain).
    pub fn list_style(mut self, style: ListStyle) -> Self {
        self.list_style = style;
        self
    }

    /// The lines between rows (default inset).
    pub fn separators(mut self, separators: Separators) -> Self {
        self.separators = separators;
        self
    }

    /// Turns pull to refresh on (as [`ScrollView::on_refresh`](crate::ScrollView::on_refresh)).
    pub fn on_refresh(
        mut self,
        refresh: impl Fn(&mut Window, &mut App) -> Task<()> + 'static,
    ) -> Self {
        self.refresh = Some(Rc::new(refresh));
        self
    }

    /// Draws the refresh indicator's content instead of the default spinner.
    pub fn indicator(
        mut self,
        slot: impl Fn(crate::RefreshState, f32, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.indicator = Some(Rc::new(slot));
        self
    }

    /// The list's accessible name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[deprecated(
        since = "0.4.0",
        note = "renamed to `accessibility_label`, as on every widget"
    )]
    /// Renamed to `accessibility_label`.
    pub fn label(self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label(label)
    }

    /// The identifier accessibility clients and UI tests see for the list (its refresh button: the id and `-refresh`).
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// The refresh button's accessible name (default "Refresh").
    pub fn refresh_label(mut self, label: impl Into<SharedString>) -> Self {
        self.refresh_label = label.into();
        self
    }
}

crate::state_style::stylable!(
    VirtualList,
    ScrollViewPart,
    parts,
    "Styles `part` while the list is in `state`: `FocusVisible` (`Root`, its keyboard ring), over its base style.",
    ScrollViewMotion,
    motion,
    "Changes the refresh indicator's transitions, starting from the theme's.",
);

impl Styled for VirtualList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for VirtualList {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The theme's sheet under the app's styles (docs/widgets-styling.md).
        self.parts = cx.theme().styles.virtual_list.then(&self.parts);
        let theme = cx.theme();
        let rule = theme.lists.refresh.rule();
        let spinner_size = theme.lists.spinner_size;
        let background = theme.colors.background;
        let ring_look = ring_style(theme, false);
        let ring_width = theme.size.focus_ring_width;
        let reduce = theme.motion.reduce_motion.resolve(cx.reduce_motion());
        let motion = ScrollViewMotion::from_theme(&theme.motion);
        let motion = match self.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let state = self.state.clone();
        let (focus, row_focus, list_state, refresher, layout, mode) = {
            let state = state.read(cx);
            (
                state.focus.clone(),
                state.row_focus.clone(),
                state.list.clone(),
                state.refresher.clone(),
                state.layout.clone(),
                state.mode,
            )
        };
        if let Some(handle) = self.track.clone() {
            // This frame's offset (a programmatic `scroll_to` fires no scroll event), then each scroll's. The list's
            // state is borrowed while its handler runs, so the handler reads the offset once it returns; a weak state
            // keeps the list from owning itself through its handler.
            handle.set_offset(list_state.scroll_px_offset_for_scrollbar());
            let weak = state.downgrade();
            list_state.set_scroll_handler(move |_, window, cx| {
                let (weak, handle) = (weak.clone(), handle.clone());
                window.defer(cx, move |window, cx| {
                    if let Some(state) = weak.upgrade() {
                        handle.set_offset(state.read(cx).list.scroll_px_offset_for_scrollbar());
                        window.refresh();
                    }
                });
            });
        }
        let viewport = list_state.viewport_bounds().size.height;
        let frame = refresher.update(cx, |refresher, cx| {
            refresher.frame(viewport, spinner_size, &rule, &motion, reduce, window, cx)
        });
        // Each section's drag, and its handler: the app's move, then the highlight follows the moved row.
        let reorders: Vec<(Entity<ReorderState>, OnReorder)> = match self.on_reorder.clone() {
            None => Vec::new(),
            Some(on_reorder) => {
                let sections = layout.rows.len();
                let mut states = state.read(cx).reorders.clone();
                states.resize_with(sections, || cx.new(|_| ReorderState::new()));
                state.update(cx, |state, _| state.reorders = states.clone());
                states
                    .into_iter()
                    .enumerate()
                    .map(|(section, reorder)| {
                        reorder
                            .read(cx)
                            .slots
                            .borrow_mut()
                            .resize(layout.rows[section], None);
                        let (on_reorder, state) = (on_reorder.clone(), state.clone());
                        let handler: OnReorder = Rc::new(move |from, to, window, cx| {
                            let (from, to) =
                                (RowIndex::new(section, from), RowIndex::new(section, to));
                            on_reorder(from, to, window, cx);
                            state.update(cx, |state, cx| state.moved(from, to, cx));
                        });
                        (reorder, handler)
                    })
                    .collect()
            }
        };
        let (rows, header) = (self.rows.clone(), self.header.clone());
        let role = match rows {
            Rows::Feed(_) => Role::Feed,
            Rows::Unset | Rows::List(_) => Role::ListBox,
        };
        let (list_style, separators) = (self.list_style, self.separators);
        let items = {
            let (state, layout, focus) = (state.clone(), layout.clone(), focus.clone());
            let row_focus = row_focus.clone();
            let (reorders, move_labels) = (reorders.clone(), self.move_labels.clone());
            move |index: usize, window: &mut Window, cx: &mut App| -> AnyElement {
                match layout.item(index) {
                    Some(Item::Header(section)) => match &header {
                        Some(header) => div()
                            .id(("header", section))
                            .role(Role::Heading)
                            .aria_level(2)
                            .child(header(section, window, cx))
                            .into_any_element(),
                        None => div().into_any_element(),
                    },
                    Some(Item::Row(ix)) => {
                        let row = match &rows {
                            Rows::List(row) => row,
                            Rows::Feed(item) => return item(ix, window, cx),
                            Rows::Unset => return div().into_any_element(),
                        };
                        let (selected, active) = {
                            let state = state.read(cx);
                            (state.is_selected(ix), state.active == Some(ix))
                        };
                        let last = layout
                            .rows
                            .get(ix.section)
                            .is_some_and(|rows| ix.row + 1 == *rows);
                        let pick = state.clone();
                        let focus = focus.clone();
                        let reorder = reorders.get(ix.section).map(|(reorder, on_reorder)| {
                            let shift = reorder.update(cx, |reorder, _| reorder.shift(ix.row));
                            RowReorder {
                                index: ix.row,
                                count: layout.rows[ix.section],
                                shift,
                                state: reorder.clone(),
                                on_reorder: on_reorder.clone(),
                                labels: move_labels.clone(),
                            }
                        });
                        let dragged = matches!(
                            reorder.as_ref().map(|reorder| reorder.shift),
                            Some(Shift::Follow(_))
                        );
                        let row = row(ix, window, cx)
                            .when_some(reorder, |row, reorder| row.reorderable(reorder))
                            .when(active, |row| row.track_focus(&row_focus))
                            .listbox_option(active, &focus)
                            .in_list(list_style, separators, last)
                            .when(mode != SelectionMode::None, |row| row.selected(selected))
                            .on_click(move |event, window, cx| {
                                window.focus(&focus, cx);
                                pick.update(cx, |state, cx| match event.modifiers().shift {
                                    true => state.extend_to(ix, cx),
                                    false => state.pick(ix, true, cx),
                                });
                            });
                        // The dragged row paints over the rows it passes.
                        match dragged {
                            true => deferred(row).with_priority(1).into_any_element(),
                            false => row.into_any_element(),
                        }
                    }
                    None => div().into_any_element(),
                }
            }
        };
        let sticky = (self.sticky && layout.headers)
            .then(|| state.read(cx).sticky_section())
            .flatten()
            .and_then(|section| {
                self.header
                    .as_ref()
                    .map(|header| header(section, window, cx))
            })
            .map(|header| {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bg(background)
                    .id("sticky-header")
                    // A copy of the header that scrolled away: screen readers read the real one.
                    .aria_hidden(true)
                    .child(header)
            });
        let request = {
            let (refresher, refresh) = (refresher.clone(), self.refresh.clone());
            move |window: &mut Window, cx: &mut App| {
                refresher.update(cx, |refresher, cx| {
                    refresher.input(RefreshInput::Request, refresh.as_ref(), &rule, window, cx)
                })
            }
        };
        let indicator = self.refresh.is_some().then(|| {
            indicator(
                &self.id,
                self.accessibility_id.clone(),
                frame,
                self.refresh_label.clone(),
                self.indicator.as_ref(),
                &self.parts,
                request.clone(),
                window,
                cx,
            )
        });
        let on =
            |state: &Entity<VirtualListState>,
             step: fn(&mut VirtualListState, &mut Context<VirtualListState>)| {
                let state = state.clone();
                move |cx: &mut App| state.update(cx, step)
            };

        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .min_h_0()
            .role(role)
            .when_some(self.label, |this, label| this.aria_label(label))
            .when_some(self.accessibility_id.clone(), |this, id| {
                this.accessibility_id(id)
            })
            .key_context(CONTEXT)
            .track_focus(&focus)
            .border(ring_width)
            .border_color(gpui::transparent_black())
            .on_action({
                let step = on(&state, |state, cx| state.move_highlight(Move::Up, cx));
                move |_: &SelectUp, _, cx| step(cx)
            })
            .on_action({
                let step = on(&state, |state, cx| state.move_highlight(Move::Down, cx));
                move |_: &SelectDown, _, cx| step(cx)
            })
            .on_action({
                let step = on(&state, |state, cx| state.move_highlight(Move::PageUp, cx));
                move |_: &SelectPageUp, _, cx| step(cx)
            })
            .on_action({
                let step = on(&state, |state, cx| state.move_highlight(Move::PageDown, cx));
                move |_: &SelectPageDown, _, cx| step(cx)
            })
            .on_action({
                let step = on(&state, |state, cx| state.move_highlight(Move::First, cx));
                move |_: &SelectFirst, _, cx| step(cx)
            })
            .on_action({
                let step = on(&state, |state, cx| state.move_highlight(Move::Last, cx));
                move |_: &SelectLast, _, cx| step(cx)
            })
            .on_action({
                let state = state.clone();
                let text_for_space = self.text_value.clone();
                move |confirm: &Confirm, window, cx| {
                    // A focused row (after its context menu) clicks itself on Enter and Space.
                    if !state.read(cx).focus.is_focused(window) {
                        cx.propagate();
                        return;
                    }
                    let now = cx.background_executor().now();
                    if confirm.secondary
                        && state.read(cx).type_select.is_typing(now, GRID_LIST_TIMEOUT)
                    {
                        if let Some(text) = text_for_space.clone() {
                            let (search, row) =
                                state.read(cx).type_to_find(" ", now, &|row| text(row, cx));
                            state.update(cx, |state, cx| state.found(search, row, cx));
                        }
                        return;
                    }
                    state.update(cx, |state, cx| {
                        // Enter acts on the row (and chooses it in a single-selection list); Space chooses, or acts
                        // in a list without selection.
                        let Some(row) = state.active else { return };
                        let activate = !confirm.secondary || state.mode == SelectionMode::None;
                        let choose = confirm.secondary || state.mode == SelectionMode::Single;
                        match choose {
                            true => state.pick(row, activate, cx),
                            false => cx.emit(VirtualListEvent::Activate(row)),
                        }
                    })
                }
            })
            .on_action({
                let (state, focus) = (state.clone(), focus.clone());
                move |_: &ShowContextMenu, window, cx| {
                    // From the list itself only: the highlighted row, once focused, takes it (or lets it pass).
                    if !focus.is_focused(window) || state.read(cx).active.is_none() {
                        return;
                    }
                    let row = state.read(cx).row_focus.clone();
                    window.focus(&row, cx);
                    window.dispatch_action(Box::new(ShowContextMenu), cx);
                }
            })
            .when(!reorders.is_empty(), |this| {
                let (up, down) = (reorders.clone(), reorders.clone());
                let (state_up, state_down) = (state.clone(), state.clone());
                this.on_action(move |_: &MoveRowUp, window, cx| {
                    move_active(&state_up, &up, -1, window, cx)
                })
                .on_action(move |_: &MoveRowDown, window, cx| {
                    move_active(&state_down, &down, 1, window, cx)
                })
            })
            .on_action({
                let state = state.clone();
                move |extend: &ExtendSelection, _, cx| {
                    state.update(cx, |state, cx| state.extend_by(extend.to, cx))
                }
            })
            .when_some(self.text_value.clone(), |this, text| {
                let state = state.clone();
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let keystroke = &event.keystroke;
                    let modified = keystroke.modifiers.control
                        || keystroke.modifiers.platform
                        || keystroke.modifiers.function;
                    let Some(typed) = keystroke.key_char.as_deref().filter(|_| !modified) else {
                        return;
                    };
                    // A space starts nothing: with no search under way it is Space (choose).
                    if typed.trim().is_empty() || !state.read(cx).focus.is_focused(window) {
                        return;
                    }
                    let now = cx.background_executor().now();
                    let text = text.clone();
                    let (search, row) = state
                        .read(cx)
                        .type_to_find(typed, now, &|row| text(row, cx));
                    state.update(cx, |state, cx| state.found(search, row, cx));
                    cx.stop_propagation();
                })
            })
            .on_action({
                let step = on(&state, |state, cx| state.select_all(cx));
                move |_: &SelectAll, _, cx| step(cx)
            })
            .when(self.refresh.is_some(), |this| {
                let request = request.clone();
                this.on_action(move |_: &Refresh, window, cx| request(window, cx))
            })
            .child(
                list(list_state.clone(), items)
                    .id(ElementId::Name(format!("{}-scroll", self.id).into()))
                    .role(Role::ScrollView)
                    .flex_grow(1.)
                    .pt(frame.inset),
            )
            .children(reorders.iter().map(|(reorder, on_reorder)| {
                let list = list_state.clone();
                drag_layer(reorder.clone(), on_reorder.clone(), move |pointer, _, _| {
                    if let Some(delta) = edge_scroll(pointer.y, list.viewport_bounds()) {
                        list.scroll_by(delta);
                    }
                })
            }))
            .children(self.scrollbars.bar(
                ElementId::Name(format!("{}-scrollbar", self.id).into()),
                &list_state,
                ScrollbarAxis::Vertical,
            ))
            .children(sticky)
            .children(self.refresh.is_some().then(|| {
                let state = state.clone();
                pull_layer(refresher.clone(), self.refresh.clone(), rule, move |cx| {
                    state.read(cx).at_top()
                })
            }))
            .children(indicator)
            .refine_style(&self.style)
            .map(|this| {
                apply_part(
                    &self.parts,
                    ScrollViewPart::Root,
                    this,
                    &[],
                    &ring_and_press(ring_look.clone(), None),
                    None,
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(rows: &[usize], headers: bool) -> Layout {
        Layout {
            rows: rows.to_vec(),
            headers,
        }
    }

    /// Flat items ↔ sections: headers first in each section, empty sections keep their header.
    #[test]
    fn items_map_to_sections_and_back() {
        let with = layout(&[2, 0, 1], true);
        let without = layout(&[2, 0, 1], false);
        // (name, layout, flat index, item)
        let rows = [
            ("first header", &with, 0, Some(Item::Header(0))),
            ("first row", &with, 1, Some(Item::Row(RowIndex::new(0, 0)))),
            ("an empty section's header", &with, 3, Some(Item::Header(1))),
            (
                "after an empty section",
                &with,
                5,
                Some(Item::Row(RowIndex::new(2, 0))),
            ),
            ("past the end", &with, 6, None),
            (
                "no headers: rows only",
                &without,
                2,
                Some(Item::Row(RowIndex::new(2, 0))),
            ),
            ("no headers: past the end", &without, 3, None),
        ];
        for (name, layout, index, item) in rows {
            assert_eq!(layout.item(index), item, "{name}");
            if let Some(item) = item {
                assert_eq!(layout.index(item), Some(index), "{name}: back");
            }
        }
        assert_eq!(with.len(), 6);
        assert_eq!(without.index(Item::Header(0)), None);
        assert_eq!(
            with.index(Item::Row(RowIndex::new(1, 0))),
            None,
            "no such row"
        );
    }

    /// The keyboard delegate: one row per (from, key) → to, across sections, stopping at the ends.
    #[test]
    fn keys_move_the_highlight_across_sections() {
        let layout = layout(&[3, 0, 12], true);
        let at = RowIndex::new;
        let rows = [
            (
                "down from nothing: the first row",
                None,
                Move::Down,
                Some(at(0, 0)),
            ),
            (
                "up from nothing: the last row",
                None,
                Move::Up,
                Some(at(2, 11)),
            ),
            (
                "down crosses a section and skips headers",
                Some(at(0, 2)),
                Move::Down,
                Some(at(2, 0)),
            ),
            ("up crosses back", Some(at(2, 0)), Move::Up, Some(at(0, 2))),
            (
                "down stops at the last row",
                Some(at(2, 11)),
                Move::Down,
                Some(at(2, 11)),
            ),
            (
                "up stops at the first row",
                Some(at(0, 0)),
                Move::Up,
                Some(at(0, 0)),
            ),
            (
                "page down moves ten",
                Some(at(0, 0)),
                Move::PageDown,
                Some(at(2, 7)),
            ),
            (
                "page down stops at the end",
                Some(at(2, 5)),
                Move::PageDown,
                Some(at(2, 11)),
            ),
            (
                "page up stops at the start",
                Some(at(2, 2)),
                Move::PageUp,
                Some(at(0, 0)),
            ),
            ("home", Some(at(2, 5)), Move::First, Some(at(0, 0))),
            ("end", Some(at(0, 1)), Move::Last, Some(at(2, 11))),
        ];
        for (name, from, key, to) in rows {
            assert_eq!(layout.moved(from, key), to, "{name}");
        }
        assert_eq!(
            super::Layout {
                rows: vec![],
                headers: true
            }
            .moved(None, Move::Down),
            None,
            "empty list"
        );
    }

    /// React Stately's selection: (mode, chosen before, row chosen) → chosen after.
    #[test]
    fn choosing_follows_the_selection_mode() {
        let (a, b) = (RowIndex::new(0, 0), RowIndex::new(0, 1));
        let rows = [
            (
                "none never chooses",
                SelectionMode::None,
                vec![a],
                b,
                vec![a],
            ),
            (
                "single replaces",
                SelectionMode::Single,
                vec![a],
                b,
                vec![b],
            ),
            (
                "single keeps a re-chosen row",
                SelectionMode::Single,
                vec![a],
                a,
                vec![a],
            ),
            (
                "multiple adds",
                SelectionMode::Multiple,
                vec![a],
                b,
                vec![a, b],
            ),
            (
                "multiple toggles off",
                SelectionMode::Multiple,
                vec![a, b],
                a,
                vec![b],
            ),
        ];
        for (name, mode, before, row, after) in rows {
            let before: BTreeSet<RowIndex> = before.into_iter().collect();
            let after: BTreeSet<RowIndex> = after.into_iter().collect();
            assert_eq!(choose(mode, &before, row), after, "{name}");
        }
    }

    use std::{
        cell::{Cell, RefCell},
        time::Duration,
    };

    use gpui::{
        Render, ScrollDelta, TestAppContext, TouchPhase, VisualTestContext,
        accesskit::{Node, NodeId, Role as A11yRole},
        point,
    };

    use crate::{
        ListRow, SwipeAction,
        button::tests::{press, tap},
        test_support::{init_with_theme, redraw_with_sheet},
    };

    type Build = fn(VirtualList) -> VirtualList;

    /// A 300 × 400 inbox: a "Pinned" section of 3 and an "All" section of 200, headers, multiple selection; counts
    /// the rows it builds and the refreshes.
    struct Inbox {
        state: Entity<VirtualListState>,
        built: Rc<Cell<usize>>,
        refreshes: Rc<Cell<usize>>,
        deleted: Rc<Cell<usize>>,
        moves: Rc<RefCell<Vec<(RowIndex, RowIndex)>>>,
        build: Build,
    }

    impl Render for Inbox {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (built, refreshes) = (self.built.clone(), self.refreshes.clone());
            let deleted = self.deleted.clone();
            let list = VirtualList::new("inbox", &self.state)
                .accessibility_label("Inbox")
                .size_full()
                .row(move |ix, _, _| {
                    built.set(built.get() + 1);
                    let deleted = deleted.clone();
                    ListRow::new(("mail", ix.section * 1000 + ix.row))
                        .title(format!("Mail {}.{}", ix.section, ix.row))
                        .trailing_actions([SwipeAction::new("Delete", move |_, _| {
                            deleted.set(deleted.get() + 1)
                        })
                        .destructive()])
                })
                .header(|section, _, _| ["Pinned", "All"][section].into_any_element())
                .text_value(|ix, _| format!("Mail {}.{}", ix.section, ix.row).into())
                .on_reorder({
                    let moves = self.moves.clone();
                    move |from, to, _, _| moves.borrow_mut().push((from, to))
                })
                .on_refresh(move |_, _| {
                    refreshes.set(refreshes.get() + 1);
                    Task::ready(())
                });
            div().size(px(300.)).h(px(400.)).child((self.build)(list))
        }
    }

    type Events = Rc<RefCell<Vec<VirtualListEvent>>>;

    struct Opened<'a> {
        cx: &'a mut VisualTestContext,
        state: Entity<VirtualListState>,
        built: Rc<Cell<usize>>,
        refreshes: Rc<Cell<usize>>,
        deleted: Rc<Cell<usize>>,
        moves: Rc<RefCell<Vec<(RowIndex, RowIndex)>>>,
        events: Events,
    }

    fn open(cx: &mut TestAppContext, build: Build) -> Opened<'_> {
        cx.update(init_with_theme);
        let (built, refreshes, deleted) = (
            Rc::new(Cell::new(0)),
            Rc::new(Cell::new(0)),
            Rc::new(Cell::new(0)),
        );
        let events: Events = Rc::default();
        let moves: Rc<RefCell<Vec<(RowIndex, RowIndex)>>> = Rc::default();
        let state = cx.update(|cx| {
            cx.new(|cx| {
                VirtualListState::new([3, 200], cx)
                    .with_headers(true)
                    .selection_mode(SelectionMode::Multiple)
            })
        });
        cx.update(|cx| {
            let events = events.clone();
            cx.subscribe(&state, move |_, event, _| events.borrow_mut().push(*event))
                .detach();
        });
        let (_, cx) = cx.add_window_view({
            let (state, built, refreshes) = (state.clone(), built.clone(), refreshes.clone());
            let deleted = deleted.clone();
            let moves = moves.clone();
            move |_, _| Inbox {
                state,
                built,
                refreshes,
                deleted,
                moves,
                build,
            }
        });
        cx.simulate_a11y_activation();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        Opened {
            cx,
            state,
            built,
            refreshes,
            deleted,
            moves,
            events,
        }
    }

    /// The window's tree now (GPUI sends the whole tree each frame).
    fn live(cx: &mut VisualTestContext) -> Vec<(NodeId, Node)> {
        cx.a11y_tree_updates().pop().expect("a tree update").nodes
    }

    /// Only the rows on screen are built, however long the list (React Native's `FlatList` windowing).
    #[gpui::test]
    fn only_visible_rows_are_built(cx: &mut TestAppContext) {
        let opened = open(cx, |list| list);
        let built = opened.built.get();
        assert!(built > 3 && built < 40, "built {built} of 203 rows");
    }

    /// The keyboard of a listbox: arrows across sections, Enter acts, Space toggles, Ctrl+A selects all, F5
    /// refreshes; the highlighted row is the focused list's active descendant.
    #[gpui::test]
    fn keys_move_choose_act_and_refresh(cx: &mut TestAppContext) {
        let Opened {
            cx,
            state,
            refreshes,
            events,
            ..
        } = open(cx, |list| list);
        let focus = state.read_with(cx, |state, _| state.focus.clone());
        cx.update(|window, cx| window.focus(&focus, cx));
        for _ in 0..4 {
            press(cx, "down");
        }
        let row = RowIndex::new(1, 0);
        assert_eq!(
            state.read_with(cx, |state, _| state.active()),
            Some(row),
            "down crosses into All"
        );
        press(cx, "enter");
        press(cx, "space");
        assert_eq!(
            &*events.borrow(),
            &[
                VirtualListEvent::Activate(row),
                VirtualListEvent::SelectionChange
            ]
        );
        assert!(state.read_with(cx, |state, _| state.is_selected(row)));
        press(cx, "ctrl-a");
        assert_eq!(
            state.read_with(cx, |state, _| state.selected().count()),
            203
        );
        press(cx, "f5");
        assert_eq!(refreshes.get(), 1);

        let nodes = live(cx);
        let list = nodes
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ListBox)
            .map(|(_, node)| node.clone())
            .expect("a listbox");
        let (active, option) = nodes
            .iter()
            .find(|(_, node)| node.label() == Some("Mail 1.0"))
            .map(|(id, node)| (*id, node.clone()))
            .expect("the highlighted row");
        assert_eq!(option.role(), A11yRole::ListBoxOption);
        assert_eq!(option.is_selected(), Some(true));
        assert_eq!(list.active_descendant(), Some(active));
    }

    /// Review B #10: Select All tells the app only when the choice changed; the Shift range's anchor follows a
    /// reordered row and starts over when the data changes.
    #[gpui::test]
    fn select_all_and_the_shift_anchor(cx: &mut TestAppContext) {
        let Opened {
            cx, state, events, ..
        } = open(cx, |list| list);
        let focus = state.read_with(cx, |state, _| state.focus.clone());
        cx.update(|window, cx| window.focus(&focus, cx));
        press(cx, "ctrl-a");
        press(cx, "ctrl-a");
        assert_eq!(
            &*events.borrow(),
            &[VirtualListEvent::SelectionChange],
            "a second Select All changes nothing"
        );
        let at = RowIndex::new;
        state.update(cx, |state, cx| {
            state.pick(at(1, 2), false, cx);
            state.moved(at(1, 2), at(1, 0), cx);
        });
        let anchor = state.read_with(cx, |state, _| (state.anchor, state.current));
        assert_eq!(
            anchor,
            (Some(at(1, 0)), Some(at(1, 0))),
            "follows the moved row"
        );
        state.update(cx, |state, cx| state.set_rows([3, 200], cx));
        let anchor = state.read_with(cx, |state, _| (state.anchor, state.current));
        assert_eq!(
            anchor,
            (Some(at(1, 0)), Some(at(1, 0))),
            "the same rows keep it"
        );
        state.update(cx, |state, cx| state.set_rows([3, 150], cx));
        let anchor = state.read_with(cx, |state, _| (state.anchor, state.current));
        assert_eq!(anchor, (None, None), "new data starts over");
    }

    /// The keyboard's way to a row's swipe actions: Shift+F10 on the list opens the highlighted row's context menu.

    #[gpui::test]
    fn shift_f10_opens_the_highlighted_rows_actions(cx: &mut TestAppContext) {
        let Opened {
            cx, state, deleted, ..
        } = open(cx, |list| list);
        let focus = state.read_with(cx, |state, _| state.focus.clone());
        cx.update(|window, cx| window.focus(&focus, cx));
        press(cx, "down");
        press(cx, "shift-f10");
        let item = live(cx)
            .into_iter()
            .find(|(_, node)| node.label() == Some("Delete") && node.role() == A11yRole::MenuItem);
        assert!(item.is_some(), "the menu lists the row's Delete");
        press(cx, "enter");
        assert_eq!(deleted.get(), 1);
    }

    /// A tap on a row chooses it and acts on it; tapping it again in a multiple-selection list unchooses it.
    #[gpui::test]
    fn a_tap_chooses_and_acts(cx: &mut TestAppContext) {
        let Opened {
            cx, state, events, ..
        } = open(cx, |list| list);
        let row = RowIndex::new(0, 1);
        let at = cx
            .update(|_, cx| {
                state
                    .read(cx)
                    .list
                    .bounds_for_item(2)
                    .map(|bounds| bounds.center())
            })
            .expect("row 0.1 is drawn");
        tap(cx, at);
        assert!(state.read_with(cx, |state, _| state.is_selected(row)));
        tap(cx, at);
        assert!(!state.read_with(cx, |state, _| state.is_selected(row)));
        let acted = events
            .borrow()
            .iter()
            .filter(|event| **event == VirtualListEvent::Activate(row))
            .count();
        assert_eq!(acted, 2);
    }

    /// Scrolled into the "All" section, its header sticks; at the top none does.
    #[gpui::test]
    fn the_current_sections_header_sticks(cx: &mut TestAppContext) {
        let Opened { cx, state, .. } = open(cx, |list| list);
        assert_eq!(state.read_with(cx, |state, _| state.sticky_section()), None);
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(150.), px(150.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-600.))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            state.read_with(cx, |state, _| state.sticky_section()),
            Some(1)
        );
    }

    /// The styling contract for the list's frame: a root style takes effect (rows follow ListRow's own rows, the
    /// refresh indicator ScrollView's).
    #[gpui::test]
    fn a_root_style_takes_effect(cx: &mut TestAppContext) {
        let Opened { cx, .. } = open(cx, |list| list.w(px(200.)));
        let scale = cx.update(|window, _| window.scale_factor()) as f64;
        let width = live(cx)
            .iter()
            .find(|(_, node)| node.role() == A11yRole::ListBox)
            .and_then(|(_, node)| node.bounds())
            .map(|bounds| (bounds.x1 - bounds.x0) / scale);
        assert_eq!(width, Some(200.));
    }

    /// The theme sheet (docs/widgets-styling.md): a row in `theme.styles.virtual_list` takes effect, and the app's own
    /// row beats it. (name, build, the list's width)
    #[gpui::test]
    fn a_theme_sheet_row_takes_effect_and_an_app_row_beats_it(cx: &mut TestAppContext) {
        let rows: [(&str, Build, f64); 2] = [
            ("the sheet's row", |list| list, 220.),
            (
                "the app's row beats it",
                |list| list.part(ScrollViewPart::Root, |s| s.w(px(240.))),
                240.,
            ),
        ];
        for (name, build, expected) in rows {
            let Opened { cx, .. } = open(cx, build);
            redraw_with_sheet(cx, |s| crate::ThemeStyles {
                virtual_list: s.virtual_list.part(ScrollViewPart::Root, |s| s.w(px(220.))),
                ..s
            });
            let scale = cx.update(|window, _| window.scale_factor()) as f64;
            let width = live(cx)
                .iter()
                .find(|(_, node)| node.role() == A11yRole::ListBox)
                .and_then(|(_, node)| node.bounds())
                .map(|bounds| (bounds.x1 - bounds.x0) / scale);
            assert_eq!(width, Some(expected), "{name}");
        }
    }

    /// React Aria's `getKeyForSearch` from the focused key, then from the start; any case.
    #[test]
    fn find_searches_from_the_highlight_then_wraps() {
        let layout = layout(&[2, 3], true);
        let texts = ["Apple", "Banana", "Cherry", "Apricot", "blueberry"];
        let text = |row: RowIndex| -> SharedString {
            texts[if row.section == 0 {
                row.row
            } else {
                2 + row.row
            }]
            .into()
        };
        let at = RowIndex::new;
        // (name, search, from, found)
        let rows = [
            ("from nothing: the first match", "a", None, Some(at(0, 0))),
            ("from the highlight on", "a", Some(at(0, 1)), Some(at(1, 1))),
            ("wraps to the start", "ch", Some(at(1, 2)), Some(at(1, 0))),
            ("case does not matter", "BLUE", None, Some(at(1, 2))),
            (
                "the highlight itself matches",
                "ban",
                Some(at(0, 1)),
                Some(at(0, 1)),
            ),
            ("no match", "kiwi", None, None),
        ];
        for (name, search, from, found) in rows {
            assert_eq!(layout.find(search, from, &text), found, "{name}");
        }
    }

    /// React Stately's `extendSelection`: (selected, anchor, current, to) → selected.
    #[test]
    fn extending_replaces_the_last_range() {
        let layout = layout(&[3, 3], false);
        let at = RowIndex::new;
        let set = |rows: &[RowIndex]| rows.iter().copied().collect::<BTreeSet<_>>();
        // (name, selected before, anchor, current, to, selected after)
        let rows = [
            (
                "down two from the anchor",
                set(&[at(0, 1)]),
                at(0, 1),
                at(0, 1),
                at(1, 0),
                set(&[at(0, 1), at(0, 2), at(1, 0)]),
            ),
            (
                "back up shrinks the range",
                set(&[at(0, 1), at(0, 2), at(1, 0)]),
                at(0, 1),
                at(1, 0),
                at(0, 2),
                set(&[at(0, 1), at(0, 2)]),
            ),
            (
                "past the anchor flips it",
                set(&[at(0, 1), at(0, 2)]),
                at(0, 1),
                at(0, 2),
                at(0, 0),
                set(&[at(0, 0), at(0, 1)]),
            ),
            (
                "other chosen rows stay",
                set(&[at(1, 2), at(0, 0)]),
                at(0, 0),
                at(0, 0),
                at(0, 1),
                set(&[at(0, 0), at(0, 1), at(1, 2)]),
            ),
        ];
        for (name, before, anchor, current, to, after) in rows {
            assert_eq!(
                extend(&layout, &before, anchor, current, to),
                after,
                "{name}"
            );
        }
    }

    /// The keyboard and pointer side: typed letters find a row, Shift+Down extends, Shift+click extends.
    #[gpui::test]
    fn typing_finds_and_shift_extends(cx: &mut TestAppContext) {
        let Opened { cx, state, .. } = open(cx, |list| list);
        let focus = state.read_with(cx, |state, _| state.focus.clone());
        cx.update(|window, cx| window.focus(&focus, cx));
        cx.simulate_keystrokes("m a i l space 1 . 2");
        assert_eq!(
            state.read_with(cx, |state, _| state.active()),
            Some(RowIndex::new(1, 2)),
            "typed Mail 1.2"
        );
        press(cx, "space");
        cx.executor().advance_clock(Duration::from_millis(1100));
        press(cx, "space");
        for _ in 0..2 {
            press(cx, "shift-down");
        }
        let chosen: Vec<RowIndex> = state.read_with(cx, |state, _| state.selected().collect());
        assert_eq!(
            chosen,
            [
                RowIndex::new(1, 2),
                RowIndex::new(1, 3),
                RowIndex::new(1, 4)
            ]
        );
        let at = cx
            .update(|_, cx| {
                state
                    .read(cx)
                    .list
                    .bounds_for_item(2)
                    .map(|bounds| bounds.center())
            })
            .expect("row 0.1 is drawn");
        cx.simulate_click(at, gpui::Modifiers::shift());
        let chosen = state.read_with(cx, |state, _| state.selected().count());
        assert_eq!(
            chosen, 5,
            "Shift+click: 0.1 to 1.2 (the anchor), replacing the old range"
        );
    }

    /// Alt+Down and Alt+Up move the highlighted row within its section, and the highlight follows it; the first
    /// row of a section goes no higher.
    #[gpui::test]
    fn alt_arrows_move_the_highlighted_row(cx: &mut TestAppContext) {
        let Opened {
            cx, state, moves, ..
        } = open(cx, |list| list);
        let focus = state.read_with(cx, |state, _| state.focus.clone());
        cx.update(|window, cx| window.focus(&focus, cx));
        press(cx, "down");
        press(cx, "alt-down");
        press(cx, "alt-down");
        press(cx, "alt-up");
        press(cx, "home");
        press(cx, "alt-up");
        let at = RowIndex::new;
        assert_eq!(
            *moves.borrow(),
            [
                (at(0, 0), at(0, 1)),
                (at(0, 1), at(0, 2)),
                (at(0, 2), at(0, 1))
            ]
        );
        assert_eq!(
            state.read_with(cx, |state, _| state.active()),
            Some(at(0, 0))
        );
    }

    /// Where the other rows go after a move (they close up behind it or make room before it).
    #[test]
    fn rows_follow_a_move() {
        // (row, from, to, after)
        let rows = [
            (2, 2, 5, 5),
            (3, 2, 5, 2),
            (5, 2, 5, 4),
            (6, 2, 5, 6),
            (1, 4, 1, 2),
            (4, 4, 1, 1),
            (0, 4, 1, 0),
        ];
        for (row, from, to, after) in rows {
            assert_eq!(
                moved_index(row, from, to),
                after,
                "row {row}: {from} → {to}"
            );
        }
    }
}
