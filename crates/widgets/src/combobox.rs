// Ports from longbridge/gpui-kit crates/component/src/combobox.rs @ 57db94a (Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE): `set_items`, `set_selected_index`, `set_selected_value`,
// `clear_selection`, `cleanable`, `menu_width`, `menu_max_h`, the overridable match (`searchable_list/delegate.rs`,
// default `contains`). From adobe/react-spectrum @ 0621b6d (Copyright 2020 Adobe. Apache-2.0, see
// third_party/react-aria/LICENSE): `react-stately/src/combobox/useComboBoxState.ts`'s rules for typed text — clearing
// the text clears the choice, leaving the field commits or reverts it (`commitValue`, `allowsCustomValue`), a list
// closed for want of matches reopens when options arrive (`closedDueToEmpty`), `onInputChange` (our `Query` event).
// From flutter/flutter packages/flutter/lib/src/material/dropdown_menu.dart @ 3.50.1 (Copyright 2014 The Flutter
// Authors. BSD-3-Clause, see third_party/flutter/LICENSE): a tap
// on the field opens the list (touch only here, so a mouse click still just places the caret).

//! A themed combobox: the WAI-ARIA editable combobox with list autocomplete and automatic selection. Typing
//! filters the options (by default to those containing the text) and makes the first one active; Enter puts the
//! active option's label in the field. Built on the ported `ComboboxRoot`, the [`TextField`] and the list in
//! [`crate::select_list`]. See docs/widgets-select.md.

use crate::i18n::{Text, text};
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Subscription, Window,
    div, prelude::FluentBuilder as _,
};

use crate::{
    ActiveTheme as _, ComboboxRoot, ControlSize, Customize, LayoutDirection, OverlayPresentation,
    Semantics, StyleSheet, StyledExt as _,
    actions::{Cancel, SelectDown, SelectUp},
    pointer::press_by_touch,
    root::advance_focus,
    select_list::{
        ClearAction, Filter, ListInput, ListLook, ListOwner, ListPopup, ListSurface, OPEN_CONTEXT,
        RenderItem, SelectAndTab, SelectAndTabPrev, SelectItem, SelectMotion, SelectPart, Target,
        anchored_list, contains, matches, present, trailing, transition,
    },
    text_field::{Editing, TextField, TextFieldEvent},
};

/// What a [`ComboboxState`] tells its subscribers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ComboboxEvent {
    /// The choice changed: an option was chosen (its index; the text is now its label), or the choice was cleared
    /// (`None`: the text was cleared, the clear button pressed, or custom text committed).
    Change(Option<usize>),
    /// The user changed the text (React Aria's `onInputChange`): load matching options here, with
    /// [`ComboboxState::set_loading`] and [`ComboboxState::set_items`].
    Query(SharedString),
}

/// The field's text against the choice (React Aria's `lastValue` and `closedDueToEmpty`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Draft {
    /// The text is the chosen option's label, or was set from code: nothing to commit.
    Synced,
    /// The user typed since the last commit: leaving the field commits or reverts it.
    Edited,
    /// As `Edited`, and the list closed because nothing matched: it reopens when matching options arrive.
    NoMatch,
}

/// What leaving the field (blur, or Enter while closed) does with edited text (React Aria's `commitValue`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Settle {
    /// The text stands (it is the chosen label, or nothing is chosen and custom text is allowed).
    Keep,
    /// The text goes back to the chosen label (empty when nothing is chosen).
    Revert(SharedString),
    /// Custom text replaces the choice: the choice is cleared, the text stays.
    ClearChoice,
}

/// The rule behind [`Settle`]: `chosen` is the chosen option's label; `custom` is
/// [`ComboboxState::allows_custom_value`].
pub(crate) fn settle(text: &str, chosen: Option<&SharedString>, custom: bool) -> Settle {
    let matches_choice = chosen.map_or(text.is_empty(), |label| label.as_ref() == text);
    match (matches_choice, custom, chosen) {
        (true, _, _) => Settle::Keep,
        (false, true, Some(_)) => Settle::ClearChoice,
        (false, true, None) => Settle::Keep,
        (false, false, chosen) => Settle::Revert(chosen.cloned().unwrap_or_default()),
    }
}

/// A combobox's options, its field, the options matching the field's text, the chosen option and the popup.
pub struct ComboboxState {
    items: Vec<SelectItem>,
    selected: Option<usize>,
    /// The text field the user types in; it holds keyboard focus (APG's combobox input).
    field: Entity<TextField>,
    /// Whether the field was last set disabled, so render only tells it when that changes.
    field_disabled: bool,
    /// Indices of the options the filter keeps for the field's text: the rows the list shows.
    shown: Vec<usize>,
    filter: Filter,
    /// Whether text that is no option's label may stand (React Aria's `allowsCustomValue`).
    custom_value: bool,
    draft: Draft,
    surface: ListSurface,
    _field_events: Subscription,
}

impl ComboboxState {
    /// `field` builds the text field (id, label, placeholder, max length:
    /// `|cx| TextField::new("lang", cx).label("Language")`); it starts with the chosen option's label. `selected` is
    /// ignored when it is out of range.
    pub fn new(
        items: Vec<SelectItem>,
        selected: Option<usize>,
        field: impl FnOnce(&mut Context<TextField>) -> TextField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let selected = selected.filter(|&ix| ix < items.len());
        let text = selected.map_or(SharedString::default(), |ix| items[ix].label.clone());
        let field = cx.new(field);
        field.update(cx, |field, cx| field.set_text(&text, window, cx));
        let field_events =
            cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
                TextFieldEvent::Change => this.text_changed(window, cx),
                TextFieldEvent::Submit => this.submit(window, cx),
                // The field's, not a focus listener here: it follows the field into another window.
                TextFieldEvent::Blur => this.leave(window, cx),
                TextFieldEvent::Select(_) | TextFieldEvent::Focus => {}
            });
        let filter: Filter = Rc::new(contains);
        Self {
            shown: matches(&items, &text, filter.as_ref()),
            items,
            selected,
            field,
            field_disabled: false,
            filter,
            custom_value: false,
            draft: Draft::Synced,
            surface: ListSurface::new(cx),
            _field_events: field_events,
        }
    }

    /// Which options the list shows for the text ([`crate::select_list::contains`] by default; also
    /// [`crate::select_list::starts_with`], or any function of the option and the text).
    pub fn with_filter(mut self, filter: impl Fn(&SelectItem, &str) -> bool + 'static) -> Self {
        self.filter = Rc::new(filter);
        self
    }

    /// Lets text that is no option's label stand when the field is left (it clears the choice); by default such
    /// text goes back to the chosen label.
    pub fn allows_custom_value(mut self, allows: bool) -> Self {
        self.custom_value = allows;
        self
    }

    /// The options, in order.
    pub fn items(&self) -> &[SelectItem] {
        &self.items
    }

    /// Replaces the options. The choice is kept by value (cleared, without an event, when no option has it); the
    /// list refilters. An open list keeps its active row in range, or closes when nothing matches; a list that
    /// closed for want of matches reopens if the field has focus and some match now.
    pub fn set_items(
        &mut self,
        items: Vec<SelectItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = self.selected_value().cloned();
        self.selected = value.and_then(|value| items.iter().position(|item| item.value == value));
        self.items = items;
        self.refresh(window, cx);
    }

    /// The chosen option's index in [`Self::items`].
    pub fn selected_index(&self) -> Option<usize> {
        self.selected
    }

    /// The chosen option's value.
    pub fn selected_value(&self) -> Option<&SharedString> {
        self.selected
            .and_then(|ix| self.items.get(ix))
            .map(|item| &item.value)
    }

    /// Chooses an option from code and puts its label in the field (empty for `None`): no [`ComboboxEvent`].
    pub fn set_selected_index(
        &mut self,
        selected: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected = selected.filter(|&ix| ix < self.items.len());
        let label = self
            .selected
            .map_or(SharedString::default(), |ix| self.items[ix].label.clone());
        self.set_text(&label, window, cx);
    }

    /// Chooses the option with this value from code (none if no option has it), as [`Self::set_selected_index`].
    pub fn set_selected_value(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.items.iter().position(|item| item.value == value);
        self.set_selected_index(selected, window, cx);
    }

    /// Clears the choice and the text from code: no [`ComboboxEvent`].
    pub fn clear_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_selected_index(None, window, cx);
    }

    /// Says whether more options are on their way: the open list shows a loading row, and opens while empty.
    pub fn set_loading(&mut self, loading: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.surface.loading = loading;
        self.refresh(window, cx);
    }

    /// Whether more options are on their way (see `set_loading`).
    pub fn is_loading(&self) -> bool {
        self.surface.loading
    }

    /// The text field, to read or change at runtime.
    pub fn field(&self) -> &Entity<TextField> {
        &self.field
    }

    /// What is in the field: a chosen label or whatever was typed.
    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.field.read(cx).text()
    }

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.surface.popup().is_open()
    }

    /// The active row of the list as shown (the filtered options) while open.
    pub fn active_index(&self) -> Option<usize> {
        self.surface.popup().active()
    }

    /// Replaces the text from code: the list filters, but does not open, and the choice stays.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_text(text, window, cx));
        self.shown = matches(&self.items, text, self.filter.as_ref());
        self.draft = Draft::Synced;
        cx.notify();
    }

    /// The user edited the text: [`ComboboxEvent::Query`]; an emptied field clears the choice (React Aria); the
    /// list filters to the matches, opens on the first (automatic selection), or closes when nothing matches.
    fn text_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text: SharedString = self.field.read(cx).text().to_owned().into();
        cx.emit(ComboboxEvent::Query(text.clone()));
        if text.is_empty() && self.selected.take().is_some() {
            cx.emit(ComboboxEvent::Change(None));
        }
        self.shown = matches(&self.items, &text, self.filter.as_ref());
        let empty = self.shown.is_empty() && !self.surface.loading;
        self.draft = if empty { Draft::NoMatch } else { Draft::Edited };
        // A sheet stays up while nothing matches (React Spectrum's tray): the person is typing in it.
        let input = match (empty, self.surface.popup()) {
            (true, ListPopup::Open { .. }) if self.surface.in_sheet() => {
                ListInput::Highlight(Target::First)
            }
            (true, _) => ListInput::Cancel,
            (false, ListPopup::Closed) => ListInput::Open(Target::First),
            (false, ListPopup::Open { .. }) => ListInput::Highlight(Target::First),
        };
        self.apply(input, window, cx);
    }

    /// After the options, the filter's input or loading changed: refilter; an open list keeps its active row in
    /// range or closes when it has nothing to show; a list closed for want of matches reopens (React Aria).
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.shown = matches(
            &self.items,
            self.field.read(cx).text(),
            self.filter.as_ref(),
        );
        let empty = self.shown.is_empty() && !self.surface.loading;
        let focused = self.field.focus_handle(cx).is_focused(window);
        match (self.surface.popup(), empty, self.draft, focused) {
            (ListPopup::Open { .. }, true, _, _) if self.surface.in_sheet() => {}
            (ListPopup::Open { .. }, true, _, _) => {
                if self.draft == Draft::Edited {
                    self.draft = Draft::NoMatch;
                }
                self.apply(ListInput::Cancel, window, cx);
            }
            (ListPopup::Open { active }, false, _, _) => {
                let keep = active.filter(|&row| row < self.shown.len());
                let target = keep.map_or(Target::First, Target::Index);
                self.apply(ListInput::Highlight(target), window, cx);
            }
            (ListPopup::Closed, false, Draft::NoMatch, true) => {
                self.draft = Draft::Edited;
                self.apply(ListInput::Open(Target::First), window, cx);
            }
            (ListPopup::Closed, _, _, _) => {}
        }
        cx.notify();
    }

    /// Enter in the field: chooses the active option while open; while closed, settles the text as leaving does.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.surface.popup() {
            ListPopup::Open { .. } => self.apply(ListInput::Commit, window, cx),
            ListPopup::Closed => self.leave(window, cx),
        }
    }

    /// Focus left the field (or Enter while closed): close, and commit or revert edited text ([`settle`]).
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(ListInput::Cancel, window, cx);
        if self.draft == Draft::Synced {
            return;
        }
        let chosen = self.selected.map(|ix| self.items[ix].label.clone());
        let text = self.field.read(cx).text().to_owned();
        match settle(&text, chosen.as_ref(), self.custom_value) {
            Settle::Keep => self.draft = Draft::Synced,
            Settle::Revert(label) => self.set_text(&label, window, cx),
            Settle::ClearChoice => {
                self.selected = None;
                self.draft = Draft::Synced;
                cx.emit(ComboboxEvent::Change(None));
            }
        }
        cx.notify();
    }

    /// The user cleared the field (the clear button, or Escape while closed): no text, no choice.
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_text("", window, cx);
        if self.selected.take().is_some() {
            cx.emit(ComboboxEvent::Change(None));
        }
    }

    fn set_disabled(&mut self, disabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.field_disabled != disabled {
            self.field_disabled = disabled;
            let editing = if disabled {
                Editing::Disabled
            } else {
                Editing::Editable
            };
            self.field
                .update(cx, |field, cx| field.set_editing(editing, window, cx));
        }
    }
}

impl ListOwner for ComboboxState {
    fn surface(&self) -> &ListSurface {
        &self.surface
    }

    fn surface_mut(&mut self) -> &mut ListSurface {
        &mut self.surface
    }

    fn rows(&self) -> Vec<(usize, &SelectItem)> {
        self.shown.iter().map(|&ix| (ix, &self.items[ix])).collect()
    }

    fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Runs `input` through the list's transition table over the rows shown; a commit puts the option's label in
    /// the field.
    fn apply(&mut self, input: ListInput, window: &mut Window, cx: &mut Context<Self>) {
        let enabled: Vec<bool> = self
            .shown
            .iter()
            .map(|&ix| !self.items[ix].disabled)
            .collect();
        let selected_row = self
            .selected
            .and_then(|ix| self.shown.iter().position(|&shown| shown == ix));
        let (popup, commit) = transition(
            self.surface.popup(),
            input,
            selected_row,
            &enabled,
            self.surface.loading,
        );
        let change = (self.surface.popup().is_open(), popup.is_open());
        present(self, change, false, Some(self.field.clone()), window, cx);
        self.surface.set(popup, input.reveals(), cx);
        if let Some(ix) = commit.and_then(|row| self.shown.get(row).copied()) {
            let label = self.items[ix].label.clone();
            self.set_text(&label, window, cx);
            if self.selected != Some(ix) {
                self.selected = Some(ix);
                cx.emit(ComboboxEvent::Change(Some(ix)));
            }
        }
        cx.notify();
    }
}

impl Focusable for ComboboxState {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl EventEmitter<ComboboxEvent> for ComboboxState {}

/// The combobox element: its text field, a ▾ (or ✕) button, and the list of matching options.
///
/// | Input | Closed | Open |
/// |---|---|---|
/// | Typing, Backspace | edits the text; opens on the first match | edits; the first match is active; no match closes |
/// | Down, Alt+Down | opens on the first match | next |
/// | Enter | settles the text, as leaving does | puts the active label in the field, closes |
/// | Up | opens on the last match | previous |
/// | Escape | clears the text and the choice | closes |
/// | Tab, Alt+Up | — | chooses, closes (Tab then moves focus on) |
/// | Click or tap: the ▾ button, option, outside | opens | closes; chooses and closes; closes |
/// | Tap on the field (touch) | opens | — |
/// | Click or tap: the ✕ ([`Combobox::cleanable`]) | clears the text and the choice | the same |
/// | Home, End, Left, Right | move the caret (the field's keys) | the same |
///
/// Leaving the field closes the list; edited text reverts to the chosen label, or with
/// [`ComboboxState::allows_custom_value`] stands and clears the choice.
#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    state: Entity<ComboboxState>,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    size: ControlSize,
    disabled: bool,
    cleanable: bool,
    menu_width: Option<Pixels>,
    menu_max_height: Option<Pixels>,
    render_item: Option<RenderItem>,
    loading_label: SharedString,
    clear_label: SharedString,
    styles: StyleSheet<SelectPart>,
    motion: Option<Customize<SelectMotion>>,
    presentation: OverlayPresentation,
    style: StyleRefinement,
}

impl Combobox {
    /// A combobox drawing `state`, which holds its options, field and choice.
    pub fn new(id: impl Into<ElementId>, state: &Entity<ComboboxState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            accessibility_id: None,
            size: ControlSize::default(),
            disabled: false,
            cleanable: false,
            menu_width: None,
            menu_max_height: None,
            render_item: None,
            loading_label: text(Text::Loading).into(),
            clear_label: text(Text::Clear).into(),
            styles: StyleSheet::default(),
            motion: None,
            presentation: OverlayPresentation::Auto,
            style: StyleRefinement::default(),
        }
    }

    /// What the open list shows as: by the size class and the opening device ([`OverlayPresentation::Auto`], the
    /// default: a sheet for touch on a compact window, with the field moved into it; a popover otherwise), or the
    /// one the app forces. A combobox has no native form: `Native` shows a sheet.
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// The name screen readers give the combobox and its list.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The id screen-reader tooling sees: its list is `<id>-listbox`, options `<id>-option-<n>`, the clear button
    /// `<id>-clear`. The combobox node is the text field (APG's editable combobox), under the field's own id.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Sets the control size: which row of the theme's `size.controls` it reads. The default is medium.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// A disabled combobox does not open or take text, is skipped by Tab and reads as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// While there is text or a choice, a ✕ button in place of the ▾ clears both.
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// The list's width (the combobox's by default); longer labels end in an ellipsis.
    pub fn menu_width(mut self, width: Pixels) -> Self {
        self.menu_width = Some(width);
        self
    }

    /// The list's tallest before it scrolls (the theme's `size.list_max_height` by default).
    pub fn menu_max_height(mut self, height: Pixels) -> Self {
        self.menu_max_height = Some(height);
        self
    }

    /// Draws each option's content (in place of its label and description).
    pub fn render_item(
        mut self,
        render: impl Fn(&SelectItem, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(render));
        self
    }

    /// What the loading row says ("Loading…" by default).
    pub fn loading_label(mut self, label: impl Into<SharedString>) -> Self {
        self.loading_label = label.into();
        self
    }

    /// What screen readers call the clear button ("Clear" by default).
    pub fn clear_label(mut self, label: impl Into<SharedString>) -> Self {
        self.clear_label = label.into();
        self
    }
}

crate::state_style::stylable!(
    Combobox,
    SelectPart,
    styles,
    "Refines one part while it is in `state`.",
    SelectMotion,
    motion,
    "Overrides the list's transitions: `.motion(|m| m.open(Spring::SNAPPY))`.",
);

/// Styles the combobox's outer box.
impl Styled for Combobox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn apply(state: &Entity<ComboboxState>, input: ListInput, window: &mut Window, cx: &mut App) {
    state.update(cx, |state, cx| state.apply(input, window, cx));
}

impl RenderOnce for Combobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let disabled = self.disabled;
        state.update(cx, |state, cx| state.set_disabled(disabled, window, cx));
        let read = state.read(cx);
        let (open, field, in_sheet) = (read.is_open(), read.field.clone(), read.surface.in_sheet());
        let focus_handle = field.focus_handle(cx);
        let text: SharedString = field.read(cx).text().to_owned().into();
        let has_value = !text.is_empty() || read.selected.is_some();
        let look = ListLook {
            presentation: self.presentation,
            label: self.label.clone(),
            accessibility_id: self.accessibility_id.clone(),
            size: self.size,
            disabled,
            opens_on: Target::First,
            list_focus: None,
            typing: false,
            width: self.menu_width,
            max_height: self.menu_max_height,
            render_item: self.render_item,
            loading_label: self.loading_label,
            styles: Rc::new(cx.theme().styles.combobox.then(&self.styles)),
            motion: {
                let theme = SelectMotion::from_theme(&cx.theme().motion);
                match self.motion {
                    Some(customize) => customize(theme),
                    None => theme,
                }
            },
        };
        let clear = (self.cleanable && has_value && !disabled).then(|| {
            let state = state.clone();
            let clear: ClearAction =
                Rc::new(move |window, cx| state.update(cx, |state, cx| state.clear(window, cx)));
            (self.clear_label, clear)
        });
        // The field draws its own outline and text; the ▾ beside it opens the list (a mouse press on the field
        // places the caret, a finger's tap also opens the list).
        let rtl = LayoutDirection::global(cx).is_rtl();
        let visual = div()
            .flex()
            .when(rtl, |this| this.flex_row_reverse())
            .flex_grow(1.)
            .items_center()
            .child(
                div()
                    .flex_1()
                    .when(!disabled && !open, |this| {
                        let state = state.clone();
                        this.capture_any_mouse_down(move |_, window, cx| {
                            if press_by_touch(window) {
                                apply(&state, ListInput::Open(Target::Selected), window, cx);
                            }
                        })
                    })
                    // While the list is in a sheet the field is there (one entity draws in one place); its text
                    // stands in here.
                    .map(|this| match in_sheet {
                        true => this
                            .px(cx.theme().size.control(self.size).padding_x)
                            .child(text.clone()),
                        false => this.child(field.clone()),
                    }),
            )
            .child(trailing(clear, &look, cx));
        let popup = anchored_list(&state, visual, look, &focus_handle, window, cx);

        // The field holds focus, so it is the combobox (APG's editable combobox: role and states on the input; its
        // value is its text); the root takes no focus and no role of its own.
        let (label, id) = (self.label, self.accessibility_id);
        field.update(cx, |field, _| {
            field.set_a11y_override(Some(Rc::new(move |node| {
                node.role(Role::EditableComboBox)
                    .aria_has_popup(gpui::accesskit::HasPopup::Listbox)
                    .aria_expanded(open)
                    .aria_autocomplete(gpui::accesskit::AutoComplete::List)
                    .when_some(label.clone(), |node, label| node.aria_label(label))
                    .when_some(id.clone(), |node, id| {
                        node.aria_controls(format!("{id}-listbox"))
                    })
            })))
        });
        let root = ComboboxRoot::new("root")
            .semantics(Semantics::Input)
            .open(open)
            .disabled(disabled)
            .on_open_change({
                let state = state.clone();
                move |open, window, cx| {
                    let input = match open {
                        true => ListInput::Open(Target::First),
                        false => ListInput::Cancel,
                    };
                    apply(&state, input, window, cx);
                }
            })
            .on_confirm({
                let state = state.clone();
                move |window, cx| apply(&state, ListInput::Commit, window, cx)
            })
            .child(popup);

        let tab = |forward: bool| {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                apply(&state, ListInput::Commit, window, cx);
                match forward {
                    true => advance_focus(window, cx, |window, cx| window.focus_next(cx)),
                    false => advance_focus(window, cx, |window, cx| window.focus_prev(cx)),
                }
            }
        };
        let (tab_next, tab_prev) = (tab(true), tab(false));
        div()
            .id(self.id)
            // A column, as `Select`'s root: its trigger stretches to the width the app gives (`.w_full()` fills a
            // column) instead of hugging the field.
            .flex()
            .flex_col()
            .when(open, |this| this.key_context(OPEN_CONTEXT))
            .on_action({
                // The root opens a closed list on Up and Down (on the first match) and lets them through: Up then
                // moves to the last match (APG), Down stays.
                let state = state.clone();
                let target = if open { Target::Previous } else { Target::Last };
                move |_: &SelectUp, window, cx| {
                    apply(&state, ListInput::Highlight(target), window, cx)
                }
            })
            .on_action({
                let state = state.clone();
                move |_: &SelectDown, window, cx| {
                    if open {
                        apply(&state, ListInput::Highlight(Target::Next), window, cx);
                    }
                }
            })
            .on_action(move |_: &SelectAndTab, window, cx| tab_next(window, cx))
            .on_action(move |_: &SelectAndTabPrev, window, cx| tab_prev(window, cx))
            .when(!disabled, |this| {
                // The root closes an open list on Escape; a closed one lets it through: APG clears the field.
                let state = state.clone();
                this.on_action(move |_: &Cancel, window, cx| {
                    state.update(cx, |state, cx| state.clear(window, cx));
                })
            })
            .child(root)
            .refine_style(&self.style)
    }
}

pub mod elastic;

#[cfg(test)]
mod tests;
