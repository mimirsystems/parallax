// Ports from longbridge/gpui-kit crates/component/src/select.rs @ 57db94a (Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE): `set_selected_value` (a choice kept by value when the options
// change), `cleanable` (a clear button that sends `Change(None)`), `menu_width`, `menu_max_h`. From adobe/react-spectrum
// @ 0621b6d (Copyright 2020 Adobe. Apache-2.0, see third_party/react-aria/LICENSE):
// `react-aria/src/selection/useTypeSelect.ts`'s Space-extends-a-running-search rule, and `useSelect`'s description
// and error message (`isInvalid`, `errorMessage`).

//! A themed select (dropdown): the WAI-ARIA select-only combobox. Built on the ported `SelectRoot`, the
//! [`crate::Popup`] and the list in [`crate::select_list`]; the look follows gpui-kit's component select, read from
//! the theme. While the list is open, keyboard focus is on the listbox (gpui-base's content focus) and the active
//! option is its accessibility active descendant; closing gives focus back to the trigger. See
//! docs/widgets-select.md.

use crate::i18n::{Text, text};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
};

use crate::{
    ActiveTheme as _, ControlSize, Customize, OverlayPresentation, SelectRoot, State, StyleSheet,
    StyledExt as _,
    actions::{SelectDown, SelectFirst, SelectLast, SelectPageDown, SelectPageUp, SelectUp},
    root::advance_focus,
    select_list::{
        ClearAction, ListInput, ListLook, ListOwner, ListPopup, ListSurface, OPEN_CONTEXT, Outline,
        RenderItem, SelectAndTab, SelectAndTabPrev, SelectItem, SelectMotion, SelectPart, Target,
        TypeAhead, TypeSpace, anchored_list, present, resolve, trailing, transition, trigger_box,
        trigger_states, type_ahead, typed_text,
    },
    theme_text::Typeset as _,
    type_ahead::LISTBOX_TIMEOUT,
};

/// What a [`SelectState`] tells its subscribers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SelectEvent {
    /// The user chose another option (its index), or cleared the choice (`None`).
    Change(Option<usize>),
}

/// A select's options, its chosen option and its popup. Create it with `cx.new`, keep it in the view, and draw it
/// with [`Select::new`].
pub struct SelectState {
    items: Vec<SelectItem>,
    selected: Option<usize>,
    surface: ListSurface,
    type_ahead: TypeAhead,
    /// The select's own focus: the trigger, a tab stop.
    focus_handle: FocusHandle,
    /// Focus while the list is open (APG's listbox focus, with the active option as its active descendant).
    list_focus: FocusHandle,
}

impl SelectState {
    /// `selected` is ignored when it is out of range.
    pub fn new(items: Vec<SelectItem>, selected: Option<usize>, cx: &mut Context<Self>) -> Self {
        Self {
            selected: selected.filter(|&ix| ix < items.len()),
            items,
            surface: ListSurface::new(cx),
            type_ahead: TypeAhead::Idle,
            focus_handle: cx.focus_handle(),
            list_focus: cx.focus_handle(),
        }
    }

    /// The options, in order.
    pub fn items(&self) -> &[SelectItem] {
        &self.items
    }

    /// Replaces the options. The choice is kept by value: it moves to the option with the same value, or is
    /// cleared when none has it (no [`SelectEvent`] either way). An open list stays open on it; an emptied one
    /// closes.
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

    /// Chooses an option from code: no [`SelectEvent`] is sent.
    pub fn set_selected_index(&mut self, selected: Option<usize>, cx: &mut Context<Self>) {
        self.selected = selected.filter(|&ix| ix < self.items.len());
        cx.notify();
    }

    /// Chooses the option with this value from code (none if no option has it): no [`SelectEvent`] is sent.
    pub fn set_selected_value(&mut self, value: &str, cx: &mut Context<Self>) {
        self.selected = self.items.iter().position(|item| item.value == value);
        cx.notify();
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

    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.surface.popup().is_open()
    }

    /// The option the keyboard is on while the list is open.
    pub fn active_index(&self) -> Option<usize> {
        self.surface.popup().active()
    }

    /// After the options or loading changed: an open list keeps its active option on the choice, or closes when
    /// it has nothing left to show.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open() {
            let enabled: Vec<bool> = self.items.iter().map(|item| !item.disabled).collect();
            match enabled.is_empty() && !self.surface.loading {
                true => self.apply(ListInput::Cancel, window, cx),
                false => {
                    let active = resolve(Target::Selected, None, self.selected, &enabled);
                    self.surface.set(ListPopup::Open { active }, true, cx);
                }
            }
        }
        cx.notify();
    }

    /// The user cleared the choice (the clear button).
    fn clear(&mut self, cx: &mut Context<Self>) {
        if self.selected.take().is_some() {
            cx.emit(SelectEvent::Change(None));
        }
        cx.notify();
    }

    /// A typed letter: opens the list if closed and moves to the next option starting with what was typed.
    fn type_letter(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let labels: Vec<(&str, bool)> = self
            .items
            .iter()
            .map(|item| (item.label.as_ref(), !item.disabled))
            .collect();
        let query = self.type_ahead.push(text, now, LISTBOX_TIMEOUT);
        let found = type_ahead(&labels, query, self.surface.popup().active());
        let input = match (self.surface.popup(), found) {
            (ListPopup::Closed, Some(ix)) => ListInput::Open(Target::Index(ix)),
            (ListPopup::Closed, None) => ListInput::Open(Target::Selected),
            (ListPopup::Open { .. }, Some(ix)) => ListInput::Highlight(Target::Index(ix)),
            (ListPopup::Open { .. }, None) => return,
        };
        self.apply(input, window, cx);
    }

    /// Space in an open list: part of a running type-ahead search, else it chooses (APG, React Aria's
    /// `useTypeSelect`).
    fn space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self
            .type_ahead
            .is_typing(cx.background_executor().now(), LISTBOX_TIMEOUT)
        {
            true => self.type_letter(" ", window, cx),
            false => self.apply(ListInput::Commit, window, cx),
        }
    }
}

impl ListOwner for SelectState {
    fn surface(&self) -> &ListSurface {
        &self.surface
    }

    fn surface_mut(&mut self) -> &mut ListSurface {
        &mut self.surface
    }

    fn rows(&self) -> Vec<(usize, &SelectItem)> {
        self.items.iter().enumerate().collect()
    }

    fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Runs `input` through the list's transition table and applies the result: focus moves into the list as it
    /// opens and back to the trigger as it closes (unless it already went elsewhere, as on a press outside).
    fn apply(&mut self, input: ListInput, window: &mut Window, cx: &mut Context<Self>) {
        let enabled: Vec<bool> = self.items.iter().map(|item| !item.disabled).collect();
        let (popup, commit) = transition(
            self.surface.popup(),
            input,
            self.selected,
            &enabled,
            self.surface.loading,
        );
        let change = (self.surface.popup().is_open(), popup.is_open());
        // First, so a sheet records the trigger as where focus goes back to.
        present(self, change, true, None, window, cx);
        match change {
            // The OS menu holds focus itself: the trigger keeps it, so it is still there after the answer.
            (false, true) if self.surface.shows_native() => {}
            (false, true) => self.list_focus.focus(window, cx),
            (true, false) => {
                self.type_ahead = TypeAhead::Idle;
                if self.list_focus.is_focused(window) {
                    self.focus_handle.focus(window, cx);
                }
            }
            (false, false) | (true, true) => {}
        }
        self.surface.set(popup, input.reveals(), cx);
        if let Some(ix) = commit.filter(|&ix| self.selected != Some(ix)) {
            self.selected = Some(ix);
            cx.emit(SelectEvent::Change(Some(ix)));
        }
        cx.notify();
    }
}

impl Focusable for SelectState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<SelectEvent> for SelectState {}

/// The select element: a trigger showing the chosen option (or the placeholder) and the list it opens, with an
/// optional description or error line under it.
///
/// | Input | Closed | Open |
/// |---|---|---|
/// | Down, Alt+Down, Enter, Space | opens on the chosen option | Down: next option; Enter, Space: choose, close |
/// | Up | opens on the first option | previous option |
/// | Home, End | opens on the first, last option | first, last option |
/// | Page Up, Page Down | — | ten options up, down |
/// | Letters | opens on the next match | next match (type-ahead); Space within a search is a letter |
/// | Escape | — | closes, nothing chosen |
/// | Tab, Alt+Up | — | chooses, closes (Tab then moves focus on) |
/// | Click or tap: trigger, option, ✕, outside | opens | closes; chooses and closes; —; closes |
///
/// An empty list does not open (unless loading). The ✕ of a [`Select::cleanable`] select clears the choice.
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    state: Entity<SelectState>,
    label: Option<SharedString>,
    placeholder: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    size: ControlSize,
    disabled: bool,
    cleanable: bool,
    menu_width: Option<Pixels>,
    menu_max_height: Option<Pixels>,
    render_item: Option<RenderItem>,
    loading_label: SharedString,
    clear_label: SharedString,
    description: Option<SharedString>,
    error: Option<SharedString>,
    invalid: bool,
    required: bool,
    styles: StyleSheet<SelectPart>,
    motion: Option<Customize<SelectMotion>>,
    render_value: Option<RenderValue>,
    presentation: OverlayPresentation,
    style: StyleRefinement,
}

/// Draws the trigger's value from the chosen option (`None`: nothing chosen) in place of its label.
pub type RenderValue = Rc<dyn Fn(Option<&SelectItem>, &mut Window, &mut App) -> AnyElement>;

impl Select {
    /// A select drawing `state`, which holds its options and choice.
    pub fn new(id: impl Into<ElementId>, state: &Entity<SelectState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            label: None,
            placeholder: None,
            accessibility_id: None,
            size: ControlSize::default(),
            disabled: false,
            cleanable: false,
            menu_width: None,
            menu_max_height: None,
            render_item: None,
            loading_label: text(Text::Loading).into(),
            clear_label: text(Text::Clear).into(),
            description: None,
            error: None,
            invalid: false,
            required: false,
            styles: StyleSheet::default(),
            motion: None,
            render_value: None,
            presentation: OverlayPresentation::Auto,
            style: StyleRefinement::default(),
        }
    }

    /// What the open list shows as: by the size class and the opening device ([`OverlayPresentation::Auto`], the
    /// default: a sheet for touch on a compact window, a popover otherwise), or the one the app forces.
    pub fn presentation(mut self, presentation: OverlayPresentation) -> Self {
        self.presentation = presentation;
        self
    }

    /// The name screen readers give the select and its list.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shown, and read as the value, while nothing is chosen.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The id screen-reader tooling sees: the select is `<id>`, its list `<id>-listbox`, options `<id>-option-<n>`.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Sets the control size: which row of the theme's `size.controls` it reads. The default is medium.
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// A disabled select does not open, is skipped by Tab and reads as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// While something is chosen, a ✕ button in place of the ▾ clears it ([`SelectEvent::Change`] with `None`).
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    /// The list's width (the trigger's by default); longer labels end in an ellipsis.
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

    /// Help text under the select, also its accessibility description.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An invalid select has a `danger` outline and shows its [`Select::error`] in place of its description.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    /// Draws the trigger's value (the chosen option, or `None`) in place of its label or placeholder.
    pub fn render_value(
        mut self,
        render: impl Fn(Option<&SelectItem>, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.render_value = Some(Rc::new(render));
        self
    }

    /// Reads as required to screen readers (`aria-required`).
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// The error message an invalid select shows (and screen readers read).
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }
}

crate::state_style::stylable!(
    Select,
    SelectPart,
    styles,
    "Refines one part while it is in `state`.",
    SelectMotion,
    motion,
    "Overrides the list's transitions: `.motion(|m| m.open(Spring::SNAPPY).highlight(Transition::INSTANT))`.",
);

/// Styles the select's outer box.
impl Styled for Select {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn apply(state: &Entity<SelectState>, input: ListInput, window: &mut Window, cx: &mut App) {
    state.update(cx, |state, cx| state.apply(input, window, cx));
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let read = state.read(cx);
        let (open, focus_handle) = (read.is_open(), read.focus_handle.clone());
        let title = read
            .selected
            .and_then(|ix| read.items.get(ix))
            .map(|item| item.label.clone());
        let value = title.clone().or(self.placeholder.clone());
        let disabled = self.disabled;
        let typing = read
            .type_ahead
            .is_typing(cx.background_executor().now(), LISTBOX_TIMEOUT);
        let (can_open, list_focus) = (
            !read.items.is_empty() || read.surface.loading,
            read.list_focus.clone(),
        );
        let look = ListLook {
            presentation: self.presentation,
            label: self.label.clone(),
            accessibility_id: self.accessibility_id.clone(),
            size: self.size,
            disabled,
            opens_on: Target::Selected,
            list_focus: Some(read.list_focus.clone()),
            typing,
            width: self.menu_width,
            max_height: self.menu_max_height,
            render_item: self.render_item,
            loading_label: self.loading_label,
            styles: Rc::new(cx.theme().styles.select.then(&self.styles)),
            motion: {
                let theme = SelectMotion::from_theme(&cx.theme().motion);
                match self.motion {
                    Some(customize) => customize(theme),
                    None => theme,
                }
            },
        };
        let chosen = read.selected.and_then(|ix| read.items.get(ix)).cloned();
        let shown: AnyElement = match &self.render_value {
            Some(render) => render(chosen.as_ref(), window, cx),
            None => value.clone().unwrap_or_default().into_any_element(),
        };
        let lit = (open || focus_handle.is_focused(window)) && !disabled;
        let clear = (self.cleanable && title.is_some() && !disabled).then(|| {
            let state = state.clone();
            let clear: ClearAction =
                Rc::new(move |_, cx| state.update(cx, |state, cx| state.clear(cx)));
            (self.clear_label, clear)
        });
        let states = trigger_states([
            (focus_handle.is_focused(window), State::FocusVisible),
            (open, State::Open),
            (self.invalid, State::Invalid),
            (disabled, State::Disabled),
        ]);
        let visual = trigger_box(
            &look,
            Outline::new(self.invalid, lit),
            &states,
            shown,
            title.is_none(),
            trailing(clear, &look, cx),
            cx,
        );
        let help_style = look.styles.resolve(
            SelectPart::HelpText,
            &trigger_states([
                (false, State::FocusVisible),
                (false, State::Open),
                (self.invalid, State::Invalid),
                (disabled, State::Disabled),
            ]),
        );
        let popup = anchored_list(&state, visual, look, &focus_handle, window, cx);
        // The line under the trigger: the error while invalid, else the description (React Aria's `useField`).
        let help = match (self.invalid, self.error, self.description) {
            (true, Some(error), _) => Some((error, cx.theme().colors.danger)),
            (_, _, Some(description)) => Some((description, cx.theme().colors.muted_foreground)),
            (_, _, None) => None,
        };

        let root = SelectRoot::new("root")
            .open(open)
            .disabled(disabled)
            .focus_handle(&focus_handle)
            // Focus moves into the list only when it can open: an empty list (not loading) stays closed.
            .when(can_open, |this| this.content_focus_handle(&list_focus))
            .when_some(self.label, |this, label| this.accessibility_label(label))
            .when_some(value, |this, value| this.accessibility_value(value))
            .when_some(self.accessibility_id, |this, id| {
                this.accessibility_controls(format!("{id}-listbox"))
                    .accessibility_id(id)
            })
            .accessibility_invalid(self.invalid)
            .accessibility_required(self.required)
            .when_some(help.clone(), |this, (text, _)| {
                this.accessibility_description(text)
            })
            .on_open_change({
                let state = state.clone();
                move |open, window, cx| {
                    let input = match open {
                        true => ListInput::Open(Target::Selected),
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

        // Keys the root leaves to the widget. Home and End open the list (APG); Page Up and Page Down only move in
        // an open one. `open` is the state this frame was drawn in, before the key.
        let on_key = |target: Target, opens: bool| {
            let state = state.clone();
            move |window: &mut Window, cx: &mut App| {
                let input = match (open, opens && !disabled) {
                    (true, _) => ListInput::Highlight(target),
                    (false, true) => ListInput::Open(target),
                    (false, false) => return,
                };
                apply(&state, input, window, cx);
            }
        };
        let (first, last) = (on_key(Target::First, true), on_key(Target::Last, true));
        let (page_up, page_down) = (
            on_key(Target::PageUp, false),
            on_key(Target::PageDown, false),
        );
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
        let (help_text, scale) = (cx.theme().text.body, cx.text_scale_factor());
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .when(open, |this| this.key_context(OPEN_CONTEXT))
            .on_action({
                // The root opens a closed list on Up and Down (on the chosen option) and lets them through: Up
                // then moves to the first option (APG), Down stays.
                let state = state.clone();
                let target = if open {
                    Target::Previous
                } else {
                    Target::First
                };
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
            .on_action({
                let state = state.clone();
                move |_: &TypeSpace, window, cx| {
                    state.update(cx, |state, cx| state.space(window, cx))
                }
            })
            .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
            .on_action(move |_: &SelectLast, window, cx| last(window, cx))
            .on_action(move |_: &SelectPageUp, window, cx| page_up(window, cx))
            .on_action(move |_: &SelectPageDown, window, cx| page_down(window, cx))
            .on_action(move |_: &SelectAndTab, window, cx| tab_next(window, cx))
            .on_action(move |_: &SelectAndTabPrev, window, cx| tab_prev(window, cx))
            .when(!disabled, |this| {
                let state = state.clone();
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if let Some(text) = typed_text(&event.keystroke) {
                        cx.stop_propagation();
                        state.update(cx, |state, cx| state.type_letter(text, window, cx));
                    }
                })
            })
            .child(root)
            .when_some(help, |this, (text, color)| {
                this.child(
                    div()
                        .typeset(help_text, scale)
                        .text_color(color)
                        .child(text)
                        .refine_style(&help_style),
                )
            })
            .refine_style(&self.style)
    }
}

pub mod elastic;
pub mod elastic_list;

#[cfg(test)]
mod tests;
