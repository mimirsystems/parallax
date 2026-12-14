// List rows and sections after longbridge/gpui-kit crates/component/src/list/list_item.rs @ 57db94a (the row's
// slots: prefix → leading, suffix → trailing, `selected`, `disabled`, `on_click`). Copyright 2024 - 2026 Longbridge.
// Apache-2.0, see third_party/gpui-kit/LICENSE. The grouped and inset-grouped section looks and the row's
// title/subtitle/trailing/accessory layout follow flutter/flutter packages/flutter/lib/src/cupertino/list_section.dart,
// packages/flutter/lib/src/cupertino/list_tile.dart and packages/flutter/lib/src/material/list_tile.dart @ 3.50.1.
// Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE. Swipe actions: swipe.rs.
//
// Dropped from gpui-kit: the list delegate, search input and loading rows (virtual_list.rs takes rows from a closure;
// a search field is the app's text field), `confirmed`, `secondary_selected`, `on_mouse_enter`.

//! Lists for settings screens and short content: [`List`] → [`ListSection`]s → [`ListRow`]s, with leading, title,
//! subtitle, trailing and accessory slots, separators, plain, grouped and inset-grouped looks, and swipe actions. Long
//! or selectable lists: [`VirtualList`](crate::VirtualList). See docs/widgets-lists.md.

use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Div, ElementId, FocusHandle, HitboxBehavior, Hsla,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement, Pixels, Point,
    RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Toggled, TouchDragEvent, TouchDragKind, TouchDragStart, TouchPhase, Window,
    accesskit::Action, canvas, deferred, div, point, prelude::FluentBuilder as _, px, size,
    transparent_black,
};
use parallax_motion::{
    Curves, LayoutExt as _, LayoutTransition, Motion, Release, Timing, Transition,
};

use crate::part_draw::{ring_style, selection_pill, stroke_polyline};
use crate::{
    ActiveTheme as _, ContextMenu, Customize, LayoutDirection, MenuItem, MotionTokens, State,
    StyleSheet, StyledExt as _,
    a11y_disabled::A11yDisabledExt as _,
    ink::pressable,
    menu::{MenuBuilder as _, ShowContextMenu},
    part_style::{Pointer, apply_part, apply_pointer},
    pointer::{Holder, hover_by_touch},
    reorder::{
        MoveRowDown, MoveRowUp, OnReorder, ReorderState, RowReorder, Shift, drag_layer, grip_lines,
        release,
    },
    swipe::{Settle, Swipe, SwipeGeometry, SwipeSide, side_on},
    theme_text::Typeset as _,
};

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The key context of a reorderable row.
const ROW_CONTEXT: &str = "ListRow";

/// A reorderable row's keys: Alt+Up and Alt+Down (Option on a Mac) move it.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("alt-up", MoveRowUp, Some(ROW_CONTEXT)),
        KeyBinding::new("alt-down", MoveRowDown, Some(ROW_CONTEXT)),
    ]);
}
type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The group name a row's surface reads its pressed state from.
const GROUP: &str = "parallax-list-row";

/// How sections look: iOS's table view styles, which Flutter's `CupertinoListSection` draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStyle {
    /// Rows edge to edge on the background (UIKit `.plain`, Material lists).
    Plain,
    /// Each section a full-width surface, with its header above and footer below (`.grouped`).
    Grouped,
    /// Each section a rounded surface inset from the edges (`.insetGrouped`, iOS Settings).
    InsetGrouped,
}

/// The lines between rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Separators {
    /// No lines.
    None,
    /// Edge to edge.
    Full,
    /// From where the row's text starts (UIKit's default `separatorInset`).
    Inset,
}

/// A mark at a row's trailing end.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Accessory {
    /// The row opens something (UIKit's `disclosureIndicator`); mirrored in right-to-left layouts.
    Chevron,
    /// The row is chosen (UIKit's `checkmark`).
    Checkmark,
    /// A value in secondary text before any other accessory (UIKit's `value1` detail text).
    Value(SharedString),
    /// The row is a switch, on or off: its click toggles it, and screen readers hear one switch with its state
    /// (Flutter's `SwitchListTile`, which merges its switch into the tile), not a button with a value. The app
    /// flips the value in [`ListRow::on_click`].
    Switch(bool),
}

/// An action a swipe reveals on one side of a row; also a context-menu item, so a mouse, the keyboard and screen
/// readers reach it (iOS `UIContextualAction`, Flutter `Dismissible`, React Native `Swipeable`).
#[derive(Clone)]
pub struct SwipeAction {
    label: SharedString,
    destructive: bool,
    tint: Option<Hsla>,
    handler: ActionHandler,
}

impl SwipeAction {
    /// An action named `label` that runs `handler` when chosen.
    pub fn new(
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            destructive: false,
            tint: None,
            handler: Rc::new(handler),
        }
    }

    /// Paints it with the theme's danger colours and marks its menu item as dangerous (UIKit's `.destructive`).
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Paints its background with `tint` instead of the theme's primary colour.
    pub fn tint(mut self, tint: impl Into<Hsla>) -> Self {
        self.tint = Some(tint.into());
        self
    }
}

/// A list's, section's or row's pieces, for `.part` and `.part_state` on [`List`], [`ListSection`] or [`ListRow`]
/// (a list's part styles reach every section and row in it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ListPart {
    /// The list's outer box.
    List,
    /// A section's surface (the rounded box in inset-grouped lists).
    Section,
    /// A section's header text.
    Header,
    /// A section's footer text.
    Footer,
    /// A row's surface: background, padding, height, the focus ring (GPUI's [`Styled`] on a row styles the box
    /// around it: width, margins).
    Row,
    /// A row's leading slot box.
    Leading,
    /// A row's title.
    Title,
    /// A row's subtitle.
    Subtitle,
    /// A row's trailing slot box.
    Trailing,
    /// A row's accessories (value text, chevron, checkmark).
    Accessory,
    /// The line under a row.
    Separator,
    /// A swipe action's button.
    Action,
    /// The grip a reorderable row is dragged by (its three lines' colour: `bg`).
    Handle,
    /// G27: the pill behind the selected row.
    SelectionPill,
}

/// The transitions a row runs; defaults from `theme.motion`. Change them with `.motion` on [`List`] or [`ListRow`].
#[derive(Clone)]
#[non_exhaustive]
pub struct ListMotion {
    /// The row's background following the pointer, a press and selection (`theme.motion.hover`).
    pub highlight: Transition,
    /// A swiped row settling open, closed or out after the finger lifts (`theme.motion.swipe`).
    pub swipe: Transition,
    /// Rows making room for a dragged one, and a dropped row landing (`theme.motion.swipe`, a spring).
    pub reorder: Transition,
}

impl ListMotion {
    /// The theme's transitions.
    pub fn from_theme(motion: &MotionTokens) -> Self {
        Self {
            highlight: motion.hover.clone(),
            swipe: motion.swipe.clone(),
            reorder: motion.swipe.clone(),
        }
    }

    /// The row's background following the pointer.
    pub fn highlight(mut self, transition: impl Into<Transition>) -> Self {
        self.highlight = transition.into();
        self
    }

    /// A swiped row settling.
    pub fn swipe(mut self, transition: impl Into<Transition>) -> Self {
        self.swipe = transition.into();
        self
    }

    /// Rows making room for a dragged one, and a dropped one landing.
    pub fn reorder(mut self, transition: impl Into<Transition>) -> Self {
        self.reorder = transition.into();
        self
    }
}

/// What a list hands each of its rows: its look, its part styles (the app's; each row and section layers the theme
/// sheet for the style under them) and motion, and where the row sits.
#[derive(Clone)]
struct Inherited {
    style: ListStyle,
    separators: Separators,
    parts: Rc<StyleSheet<ListPart>>,
    motion: Option<Rc<dyn Fn(ListMotion) -> ListMotion>>,
    /// Rows move to their new places on insert, remove and reorder ([`List::animated_layout`]).
    animated_layout: bool,
    last: bool,
}

impl Inherited {
    fn standalone() -> Self {
        Self {
            style: ListStyle::Plain,
            separators: Separators::None,
            parts: Rc::new(StyleSheet::default()),
            motion: None,
            animated_layout: false,
            last: true,
        }
    }
}

/// A list: sections of rows, in one of iOS's table styles. Put it in a [`ScrollView`](crate::ScrollView) to scroll.
///
/// ```ignore
/// List::new("settings").list_style(ListStyle::InsetGrouped).section(
///     ListSection::new("network").header("Network")
///         .row(ListRow::new("wifi").title("Wi-Fi").trailing(wifi_switch))
///         .row(ListRow::new("bt").title("Bluetooth").accessory(Accessory::Value("On".into()))
///             .accessory(Accessory::Chevron).on_click(open_bluetooth)),
/// )
/// ```
#[derive(IntoElement)]
pub struct List {
    id: ElementId,
    style: StyleRefinement,
    list_style: ListStyle,
    separators: Separators,
    parts: StyleSheet<ListPart>,
    motion: Option<Rc<dyn Fn(ListMotion) -> ListMotion>>,
    animated_layout: bool,
    label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    sections: Vec<ListSection>,
}

impl List {
    /// An empty plain list with inset separators; `id` keys its state.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            list_style: ListStyle::Plain,
            separators: Separators::Inset,
            parts: StyleSheet::default(),
            motion: None,
            animated_layout: false,
            label: None,
            accessibility_id: None,
            sections: Vec::new(),
        }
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

    /// The identifier accessibility clients and UI tests see for the list.
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Rows spring to their new places when one is inserted, removed or reordered, and when a row above changes
    /// height (off by default). The move is `ListMotion::reorder` (the theme's swipe spring); reduce motion makes it
    /// a jump. Rows are known by their ids, so keep a row's id with its data.
    pub fn animated_layout(mut self, animated_layout: bool) -> Self {
        self.animated_layout = animated_layout;
        self
    }

    /// Adds `section` after the others.
    pub fn section(mut self, section: ListSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Adds `sections` after the others.
    pub fn sections(mut self, sections: impl IntoIterator<Item = ListSection>) -> Self {
        self.sections.extend(sections);
        self
    }
}

crate::state_style::stylable!(
    List,
    ListPart,
    parts,
    "Refines `part` while a row is in `state`: `Hovered`, `Pressed`, `FocusVisible`, `Selected`, `Open` (swiped open) or `Disabled`.",
    ListMotion,
    motion,
    "Changes every row's transitions, starting from the theme's.",
);

impl Styled for List {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for List {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let lists = cx.theme().lists;
        let own = cx.theme().styles.list.of(self.list_style).then(&self.parts);
        let inherited = Inherited {
            style: self.list_style,
            separators: self.separators,
            parts: Rc::new(self.parts),
            motion: self.motion,
            animated_layout: self.animated_layout,
            last: false,
        };
        let gap = match self.list_style {
            ListStyle::Plain => px(0.),
            ListStyle::Grouped | ListStyle::InsetGrouped => lists.section_gap,
        };
        div()
            .id(self.id)
            .role(Role::List)
            .when_some(self.label, |this, label| this.aria_label(label))
            .when_some(self.accessibility_id, |this, id| this.accessibility_id(id))
            .flex()
            .flex_col()
            .gap(gap)
            .children(
                self.sections
                    .into_iter()
                    .map(|section| section.inherit(inherited.clone())),
            )
            .refine_style(&self.style)
            .refine_style(&own.resolve(ListPart::List, &[]))
    }
}

/// A section of a [`List`]: a header, rows, a footer. In a grouped list its rows sit on one surface.
#[derive(IntoElement)]
pub struct ListSection {
    id: ElementId,
    style: StyleRefinement,
    parts: StyleSheet<ListPart>,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    rows: Vec<ListRow>,
    on_reorder: Option<OnReorder>,
    move_labels: [SharedString; 2],
    animated_layout: bool,
    inherited: Option<Inherited>,
}

impl ListSection {
    /// An empty section with no header or footer; `id` keys its state.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            header: None,
            footer: None,
            rows: Vec::new(),
            on_reorder: None,
            move_labels: ["Move up".into(), "Move down".into()],
            animated_layout: false,
            inherited: None,
        }
    }

    /// The header: text, or any element (a slot).
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// The footer: text, or any element.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Adds `row` after the others.
    pub fn row(mut self, row: ListRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Adds `rows` after the others.
    pub fn rows(mut self, rows: impl IntoIterator<Item = ListRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// Makes the rows reorderable: each gets a grip (drag it with a mouse or a finger; the list scrolls near its
    /// edges), Alt+Up / Alt+Down (Option on a Mac) moves the focused row, and screen readers get "Move up" and
    /// "Move down" actions. `on_reorder(from, to)` is told where the row ends up; the app moves its data.
    pub fn on_reorder(
        mut self,
        on_reorder: impl Fn(usize, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(on_reorder));
        self
    }

    /// The screen reader's move actions' names (default "Move up", "Move down"), for the app's language.
    pub fn move_labels(
        mut self,
        up: impl Into<SharedString>,
        down: impl Into<SharedString>,
    ) -> Self {
        self.move_labels = [up.into(), down.into()];
        self
    }

    /// Rows spring to their new places, for a section shown on its own (see [`List::animated_layout`]; a list's
    /// setting reaches its sections).
    pub fn animated_layout(mut self, animated_layout: bool) -> Self {
        self.animated_layout = animated_layout;
        self
    }

    fn inherit(mut self, inherited: Inherited) -> Self {
        self.inherited = Some(inherited);
        self
    }
}

crate::state_style::stylable!(
    ListSection,
    ListPart,
    parts,
    "A section sets no state of its own; here for the shared contract.",
);

impl Styled for ListSection {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ListSection {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (colors, lists, radius) = (theme.colors, theme.lists, theme.radius);
        let inherited = self.inherited.unwrap_or_else(Inherited::standalone);
        let style = inherited.style;
        let parts = theme
            .styles
            .list
            .of(style)
            .then(&inherited.parts)
            .then(&self.parts);
        let resolve = |part| parts.resolve(part, &[]);
        // Style → (surface fill, horizontal margin, corner radius). Add a style with a row.
        let (fill, margin, corners) = match style {
            ListStyle::Plain => (colors.background, px(0.), px(0.)),
            ListStyle::Grouped => (colors.surface, px(0.), px(0.)),
            ListStyle::InsetGrouped => (colors.surface, lists.inset_margin, radius.lg),
        };
        let text = |id: &'static str, content: AnyElement, part: ListPart| {
            div()
                .id(id)
                .px(margin + lists.row_padding_x)
                .py(lists.section_padding_y)
                .typeset(theme.text.body_small, cx.text_scale_factor())
                .text_color(colors.muted_foreground)
                .child(content)
                .refine_style(&resolve(part))
        };
        let header = self.header.map(|header| {
            text("header", header, ListPart::Header)
                .role(Role::Heading)
                .aria_level(2)
        });
        let footer = self
            .footer
            .map(|footer| text("footer", footer, ListPart::Footer));
        // Animated layout: rows move by the list's reorder transition, each under a window-wide id (section id, row id).
        let layout = (self.animated_layout || inherited.animated_layout).then(|| {
            let motion = ListMotion::from_theme(&theme.motion);
            let motion = match &inherited.motion {
                Some(build) => build(motion),
                None => motion,
            };
            let scope = SharedString::from(self.id.to_string());
            (
                scope,
                LayoutTransition::from(motion.reorder),
                theme.motion.reduce_motion,
            )
        });
        let count = self.rows.len();
        let reorder = self.on_reorder.clone().map(|on_reorder| {
            let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ReorderState::new());
            state.read(cx).slots.borrow_mut().resize(count, None);
            (state, on_reorder)
        });
        let rows: Vec<AnyElement> = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(index, row)| {
                let key = row.id.clone();
                let row = row.inherit(Inherited {
                    last: index + 1 == count,
                    ..inherited.clone()
                });
                let (row, shift) = match &reorder {
                    None => (row.into_any_element(), Shift::Rest),
                    Some((state, on_reorder)) => {
                        let shift = state.update(cx, |state, _| state.shift(index));
                        let row = row.reorderable(RowReorder {
                            index,
                            count,
                            shift,
                            state: state.clone(),
                            on_reorder: on_reorder.clone(),
                            labels: self.move_labels.clone(),
                        });
                        // The dragged row paints over the rows it passes.
                        let row = match shift {
                            Shift::Follow(_) => deferred(row).with_priority(1).into_any_element(),
                            Shift::Rest | Shift::Aside(_) | Shift::Land(_) => {
                                row.into_any_element()
                            }
                        };
                        (row, shift)
                    }
                };
                let Some((scope, transition, reduce_motion)) = &layout else {
                    return row;
                };
                // A dropped row already slides from where it was let go (its landing), so its jump to the new slot
                // is not animated twice. Rows making room cancel out: their shift and their slot move by one spring.
                let transition = match shift {
                    Shift::Land(_) => Timing::new(Duration::ZERO, Curves::LINEAR).into(),
                    Shift::Rest | Shift::Follow(_) | Shift::Aside(_) => transition.clone(),
                };
                // A slot of its own: a reorder's shift moves the row inside it, so a drag is not a layout change.
                div()
                    .child(row)
                    .layout(
                        ElementId::NamedChild(Arc::new(key), scope.clone()),
                        transition,
                    )
                    .with_reduce_motion(*reduce_motion)
                    .into_any_element()
            })
            .collect();
        // While a mouse drags, follow it; near a scroll view's edge, ask it to scroll (patch 0111's reveal).
        let drag = reorder.map(|(state, on_reorder)| {
            drag_layer(state, on_reorder, |pointer, window, _| {
                let near =
                    Bounds::new(point(pointer.x, pointer.y - px(24.)), size(px(1.), px(48.)));
                window.request_autoscroll(near);
            })
        });
        div()
            .id(self.id)
            .role(Role::Group)
            .flex()
            .flex_col()
            .children(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .mx(margin)
                    .rounded(corners)
                    .overflow_hidden()
                    .bg(fill)
                    .children(rows)
                    .children(drag)
                    .refine_style(&resolve(ListPart::Section)),
            )
            .children(footer)
            .refine_style(&self.style)
    }
}

/// Per-row state kept across frames.
struct RowState {
    focus: FocusHandle,
    hovered: bool,
    background: Motion<Hsla>,
    target: Hsla,
    swipe: Swipe,
    /// The swipe: `x` is the row's offset, `y` the finger's travel across it (never drawn: tracked so the release
    /// velocity has its across part for `Dismiss`). The motion tracks the clamped offset, so toward a side without
    /// actions the row reads as still, as it is.
    offset: Motion<Point<Pixels>>,
    width: f32,
    /// The swipe's touch, by position.
    touch: SwipeTouch,
    /// How far a reorder moves the row from its place, and where it is headed.
    shift: Motion<f32>,
    shift_target: f32,
}

/// A row's swipe touch: none, offered (the touch it competes for, by its start position) until it wins or loses,
/// then won (where the drag won: the slop already travelled is not counted).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SwipeTouch {
    Idle,
    Offered(Holder),
    Won { by: Holder, at: Point<Pixels> },
}

/// What a row does with input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Activity {
    /// No click handler: a plain list item, read but not focused.
    Static,
    /// Focusable, clicked by pointer, touch, Enter and Space.
    Interactive,
    /// Muted, out of the Tab order, ignores everything.
    Disabled,
}

/// A list row: leading, title and subtitle, trailing and accessory slots; a click; a selected look; swipe actions.
///
/// With an [`on_click`](Self::on_click) it is a focusable button (Enter and Space click it); without, a list item. Its
/// surface is at least the theme's `size.min_touch_target` and `lists.row_min_height` tall.
#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    style: StyleRefinement,
    parts: StyleSheet<ListPart>,
    motion: Option<Customize<ListMotion>>,
    leading: Option<AnyElement>,
    title: Option<SharedString>,
    subtitle: Option<SharedString>,
    content: Option<AnyElement>,
    trailing: Option<AnyElement>,
    accessories: Vec<Accessory>,
    on_click: Option<ClickHandler>,
    selected: Option<bool>,
    disabled: bool,
    active: bool,
    leading_actions: Vec<SwipeAction>,
    trailing_actions: Vec<SwipeAction>,
    full_swipe: bool,
    accessibility_label: Option<SharedString>,
    accessibility_id: Option<SharedString>,
    role: Option<Role>,
    focus: Option<FocusHandle>,
    /// In a virtual list: the list's focus handle, which this row is the active descendant of while highlighted.
    list_focus: Option<FocusHandle>,
    /// In a reorderable group: its place, how it moves this frame, the group.
    reorder: Option<RowReorder>,
    inherited: Option<Inherited>,
}

impl ListRow {
    /// An empty, static row; `id` keys its state.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            parts: StyleSheet::default(),
            motion: None,
            leading: None,
            title: None,
            subtitle: None,
            content: None,
            trailing: None,
            accessories: Vec::new(),
            on_click: None,
            selected: None,
            disabled: false,
            active: false,
            leading_actions: Vec::new(),
            trailing_actions: Vec::new(),
            full_swipe: true,
            accessibility_label: None,
            accessibility_id: None,
            role: None,
            focus: None,
            list_focus: None,
            reorder: None,
            inherited: None,
        }
    }

    /// An icon, avatar or image before the text.
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    /// The row's title, also its accessible name unless [`accessibility_label`](Self::accessibility_label) is set.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Secondary text under the title, read as the row's description.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Replaces the title and subtitle with the app's own element (a slot).
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// A control or text after the title (a switch, a badge, a time).
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    /// Adds an accessory at the trailing end, after the trailing slot, in the order given.
    pub fn accessory(mut self, accessory: Accessory) -> Self {
        self.accessories.push(accessory);
        self
    }

    /// Makes the row a focusable button: pointer, touch, Enter and Space click it.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Shows the row chosen (or not): the selected look, and `aria-selected` for screen readers.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Mutes the row and skips it: no presses, swipes or keyboard focus.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Actions a swipe toward the trailing edge reveals (iOS's trailing actions), listed from the edge inward.
    pub fn trailing_actions(mut self, actions: impl IntoIterator<Item = SwipeAction>) -> Self {
        self.trailing_actions.extend(actions);
        self
    }

    /// Actions a swipe toward the leading edge reveals, listed from the edge inward.
    pub fn leading_actions(mut self, actions: impl IntoIterator<Item = SwipeAction>) -> Self {
        self.leading_actions.extend(actions);
        self
    }

    /// Whether swiping far across runs a side's outermost action (default on, as UIKit's
    /// `performsFirstActionWithFullSwipe`).
    pub fn full_swipe(mut self, full_swipe: bool) -> Self {
        self.full_swipe = full_swipe;
        self
    }

    /// The name screen readers read instead of the title.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The identifier accessibility clients and UI tests see for the row (its swipe actions: the id, `-action-` and the action's index; their menu items: `-menu-` and the index, leading actions first).
    pub fn accessibility_id(mut self, id: impl Into<SharedString>) -> Self {
        self.accessibility_id = Some(id.into());
        self
    }

    /// Uses the app's focus handle for the row.
    pub fn track_focus(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    fn inherit(mut self, inherited: Inherited) -> Self {
        self.inherited = Some(inherited);
        self
    }

    /// Set by a reorderable section or virtual list.
    pub(crate) fn reorderable(mut self, reorder: RowReorder) -> Self {
        self.reorder = Some(reorder);
        self
    }

    /// Set by the virtual list: the row is a listbox option, its keyboard highlight is on (`active`).
    pub(crate) fn listbox_option(mut self, active: bool, list: &FocusHandle) -> Self {
        self.role = Some(Role::ListBoxOption);
        self.active = active;
        self.list_focus = Some(list.clone());
        self
    }

    /// Set by the virtual list: the look its rows share.
    pub(crate) fn in_list(mut self, style: ListStyle, separators: Separators, last: bool) -> Self {
        self.inherited = Some(Inherited {
            style,
            separators,
            last,
            ..Inherited::standalone()
        });
        self
    }

    fn activity(&self) -> Activity {
        let actions = !(self.leading_actions.is_empty() && self.trailing_actions.is_empty());
        match (
            self.disabled,
            self.on_click.is_some() || self.role.is_some() || actions || self.reorder.is_some(),
        ) {
            (true, _) => Activity::Disabled,
            (false, true) => Activity::Interactive,
            (false, false) => Activity::Static,
        }
    }
}

crate::state_style::stylable!(
    ListRow,
    ListPart,
    parts,
    "Refines `part` while the row is in `state`.",
    ListMotion,
    motion,
    "Changes the row's transitions, starting from the list's (or the theme's).",
);

impl Styled for ListRow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A chevron (pointing to the trailing side) or a checkmark, stroked in `color` inside `size`.
fn mark(accessory: &Accessory, size: Pixels, stroke: Pixels, color: Hsla, rtl: bool) -> AnyElement {
    // Accessory → polyline in a unit box. Add a mark with a row.
    let points: &'static [(f32, f32)] = match accessory {
        Accessory::Chevron => &[(0.35, 0.2), (0.65, 0.5), (0.35, 0.8)],
        Accessory::Checkmark => &[(0.15, 0.55), (0.4, 0.8), (0.85, 0.25)],
        Accessory::Value(_) | Accessory::Switch(_) => &[],
    };
    let mirror = rtl && *accessory == Accessory::Chevron;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            stroke_polyline(window, bounds, points, mirror, stroke, color);
        },
    )
    .size(size)
    .flex_none()
    .into_any_element()
}

/// Moves a reorderable row one place up (`by` -1) or down (+1), if it can.
fn move_row(reorder: &RowReorder, by: isize, window: &mut Window, cx: &mut App) {
    let to = reorder
        .index
        .checked_add_signed(by)
        .filter(|to| *to < reorder.count);
    if let Some(to) = to {
        (reorder.on_reorder)(reorder.index, to, window, cx);
    }
}

/// A reorderable row's keys (Alt+Up / Alt+Down) and screen-reader actions ("Move up", "Move down", patch 0120;
/// ids 1000 on, clear of the swipe actions' indices).
fn move_by_keys(row: Stateful<Div>, reorder: RowReorder) -> Stateful<Div> {
    // (custom action id, step, label index, offered when): add a move with a row.
    let moves = [
        (1000, -1, 0, reorder.index > 0),
        (1001, 1, 1, reorder.index + 1 < reorder.count),
    ];
    let row = row
        .key_context(ROW_CONTEXT)
        .on_action({
            let reorder = reorder.clone();
            move |_: &MoveRowUp, window, cx| move_row(&reorder, -1, window, cx)
        })
        .on_action({
            let reorder = reorder.clone();
            move |_: &MoveRowDown, window, cx| move_row(&reorder, 1, window, cx)
        });
    moves
        .into_iter()
        .filter(|(.., offered)| *offered)
        .fold(row, |row, (id, by, label, _)| {
            let reorder = reorder.clone();
            row.aria_custom_action(id, reorder.labels[label].clone(), move |window, cx| {
                move_row(&reorder, by, window, cx)
            })
        })
}

/// The grip: a mouse press starts a drag (the group's drag layer follows it); a finger on it claims the touch, so a
/// drag on the grip moves the row instead of scrolling. Hidden from screen readers: they move rows with
/// the row's own actions.
fn grip(reorder: RowReorder, style: StyleRefinement, color: Hsla, gap: Pixels) -> impl IntoElement {
    let lines = grip_lines(gap * 1.5, gap / 6., gap / 4., color);
    let (mouse, touch) = (reorder.clone(), reorder);
    div()
        .id("reorder-grip")
        .aria_hidden(true)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(gap * 2.5)
        .self_stretch()
        .cursor_grab()
        .child(lines)
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            cx.stop_propagation();
            let index = mouse.index;
            mouse.state.update(cx, |state, cx| {
                state.grab(index, event.position, window, cx)
            });
        })
        .child(
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let touch = touch.clone();
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if !phase.bubble() {
                            return;
                        }
                        let start = event.start_position;
                        match (event.phase, event.start) {
                            // A finger on the grip claims the touch at once (a dedicated handle, as UIKit's
                            // reorder control): no slop, no scrolling.
                            (TouchPhase::Started, TouchDragStart::Down) => {
                                if hitbox.is_hovered(window)
                                    && !window.default_prevented()
                                    && touch.state.read(cx).open(window)
                                {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                    let index = touch.index;
                                    touch.state.update(cx, |state, cx| {
                                        state.grab(index, start, window, cx)
                                    });
                                }
                            }
                            (TouchPhase::Moved, _) if touch.state.read(cx).is_own(window) => {
                                cx.stop_propagation();
                                touch
                                    .state
                                    .update(cx, |state, cx| state.drag_to(event.position, cx));
                            }
                            (TouchPhase::Ended | TouchPhase::Cancelled, _)
                                if touch.state.read(cx).is_own(window) =>
                            {
                                cx.stop_propagation();
                                release(&touch.state, &touch.on_reorder, window, cx);
                            }
                            _ => {}
                        }
                    });
                },
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0(),
        )
        .refine_style(&style)
}

impl RenderOnce for ListRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.render_row(window, cx)
    }
}

impl ListRow {
    fn render_row(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let theme = cx.theme();
        let (colors, size, lists) = (theme.colors, theme.size, theme.lists);
        let pill = theme.parts.pill.enabled;
        let ring_look = ring_style(theme, false);
        let reduce_motion = theme.motion.reduce_motion;
        let direction = LayoutDirection::global(cx);
        let rtl = direction.is_rtl();
        let inherited = self.inherited.clone().unwrap_or_else(Inherited::standalone);
        let motion = ListMotion::from_theme(&theme.motion);
        let motion = match &inherited.motion {
            Some(build) => build(motion),
            None => motion,
        };
        let activity = self.activity();
        let motion = match self.motion.take() {
            Some(build) => build(motion),
            None => motion,
        };
        let interactive = activity == Activity::Interactive;
        let selected = self.selected.unwrap_or(false);
        let rest = match inherited.style {
            ListStyle::Plain => colors.background,
            ListStyle::Grouped | ListStyle::InsetGrouped => colors.surface,
        };
        let (body, small, scale) = (
            theme.text.body,
            theme.text.body_small,
            cx.text_scale_factor(),
        );
        let sheet = theme.styles.list.of(inherited.style);

        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| RowState {
            focus: cx.focus_handle(),
            hovered: false,
            background: Motion::new(rest).with_reduce_motion(reduce_motion),
            target: rest,
            swipe: Swipe::Closed,
            offset: Motion::new(Point::default()).with_reduce_motion(reduce_motion),
            width: 0.,
            touch: SwipeTouch::Idle,
            shift: Motion::new(0.).with_reduce_motion(reduce_motion),
            shift_target: 0.,
        });
        let focus = self
            .focus
            .clone()
            .unwrap_or_else(|| state.read(cx).focus.clone());
        let hovered = interactive && (state.read(cx).hovered || self.active);
        // Hovered or selected rows take the accent fill.
        let target = match (hovered, selected) {
            (true, _) | (false, true) => colors.accent,
            (false, false) => rest,
        };

        // Swipe geometry, physical: the trailing side's actions sit on the right in left-to-right layouts.
        let action_width = f32::from(lists.swipe_action_width);
        let (left_actions, right_actions) = match rtl {
            false => (&self.leading_actions, &self.trailing_actions),
            true => (&self.trailing_actions, &self.leading_actions),
        };
        let swipeable = activity != Activity::Disabled
            && !(self.leading_actions.is_empty() && self.trailing_actions.is_empty());
        let geometry = SwipeGeometry {
            row_width: state.read(cx).width,
            left: left_actions.len() as f32 * action_width,
            right: right_actions.len() as f32 * action_width,
            full_left: self.full_swipe && !left_actions.is_empty(),
            full_right: self.full_swipe && !right_actions.is_empty(),
            dismiss: lists.swipe_dismiss,
        };
        let (background, offset, swipe) = state.update(cx, |state, cx| {
            if state.target != target {
                state.target = target;
                state.background.to(target, motion.highlight.clone());
            }
            let background = state.background.sample(window, cx);
            let offset = f32::from(state.offset.sample(window, cx).x);
            (background, offset, state.swipe)
        });
        // A full swipe's slide out is done: run the action after this frame, then close.
        if let Swipe::Triggered(side) = swipe
            && !state.read(cx).offset.is_animating()
        {
            let outermost = match side {
                SwipeSide::Leading => self.leading_actions.first(),
                SwipeSide::Trailing => self.trailing_actions.first(),
            };
            if let Some(action) = outermost.cloned() {
                window.defer(cx, move |window, cx| (action.handler)(window, cx));
            }
            state.update(cx, |state, _| {
                state.swipe = Swipe::Closed;
                state.offset.set(Point::default());
            });
        }
        let open = matches!(swipe, Swipe::Open(_));
        let reorder_transition = motion.reorder.clone();
        let shift = state.update(cx, |state, cx| {
            let shift = self
                .reorder
                .as_ref()
                .map_or(Shift::Rest, |reorder| reorder.shift);
            let target = match shift {
                Shift::Rest | Shift::Land(_) => 0.,
                Shift::Follow(by) | Shift::Aside(by) => f32::from(by),
            };
            match shift {
                Shift::Follow(by) => state.shift.set(f32::from(by)),
                Shift::Land(from) => {
                    state.shift.set(f32::from(from));
                    state.shift.to(0., reorder_transition);
                }
                Shift::Rest | Shift::Aside(_) if state.shift_target != target => {
                    state.shift.to(target, reorder_transition)
                }
                Shift::Rest | Shift::Aside(_) => {}
            }
            state.shift_target = target;
            state.shift.sample(window, cx)
        });
        let dragged = matches!(
            self.reorder.as_ref().map(|reorder| reorder.shift),
            Some(Shift::Follow(_))
        );

        let states: Vec<State> = [
            hovered.then_some(State::Hovered),
            (self.active && window.last_input_was_keyboard()).then_some(State::FocusVisible),
            selected.then_some(State::Selected),
            open.then_some(State::Open),
            (activity == Activity::Disabled).then_some(State::Disabled),
        ]
        .into_iter()
        .flatten()
        .collect();
        // The list's styles, then the row's own.
        let parts = sheet.then(&inherited.parts).then(&self.parts);
        let resolve = |part: ListPart| parts.resolve(part, &states);
        // GPUI's paint-time states on the theme's look: the row presses as one (its group) and shows the keyboard
        // ring on its outer box.
        let (pressed, ring) = match interactive {
            true => (
                vec![(
                    State::Pressed,
                    Pointer::Press,
                    StyleRefinement::default().bg(colors.muted),
                )],
                vec![(
                    State::FocusVisible,
                    Pointer::FocusVisible,
                    ring_look.clone(),
                )],
            ),
            false => (Vec::new(), Vec::new()),
        };

        // Slots: leading, text, trailing, accessories.
        let has_leading = self.leading.is_some();
        let leading = self.leading.map(|leading| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .min_w(lists.leading_size)
                .child(leading)
                .refine_style(&resolve(ListPart::Leading))
        });
        let muted = match activity {
            Activity::Disabled => colors.muted_foreground,
            Activity::Static | Activity::Interactive => colors.foreground,
        };
        let text = match self.content {
            Some(content) => content,
            None => div()
                .flex()
                .flex_col()
                .min_w_0()
                .children(self.title.clone().map(|title| {
                    div()
                        .typeset(body, scale)
                        .text_color(muted)
                        .child(title)
                        .refine_style(&resolve(ListPart::Title))
                }))
                .children(self.subtitle.clone().map(|subtitle| {
                    div()
                        .typeset(small, scale)
                        .text_color(colors.muted_foreground)
                        .child(subtitle)
                        .refine_style(&resolve(ListPart::Subtitle))
                }))
                .into_any_element(),
        };
        let trailing = self.trailing.map(|trailing| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .child(trailing)
                .refine_style(&resolve(ListPart::Trailing))
        });
        let toggle = size.toggle(crate::ControlSize::Medium);
        let mark_size = toggle.indicator;
        let value = self
            .accessories
            .iter()
            .find_map(|accessory| match accessory {
                Accessory::Value(value) => Some(value.clone()),
                Accessory::Chevron | Accessory::Checkmark | Accessory::Switch(_) => None,
            });
        let switched = self
            .accessories
            .iter()
            .find_map(|accessory| match accessory {
                Accessory::Switch(on) => Some(*on),
                Accessory::Chevron | Accessory::Checkmark | Accessory::Value(_) => None,
            });
        let accessories = self.accessories.iter().map(|accessory| {
            let content = match accessory {
                Accessory::Value(value) => div()
                    .typeset(body, scale)
                    .text_color(colors.muted_foreground)
                    .child(value.clone())
                    .into_any_element(),
                Accessory::Chevron => mark(
                    accessory,
                    mark_size,
                    toggle.mark_stroke,
                    colors.muted_foreground,
                    rtl,
                ),
                Accessory::Checkmark => mark(
                    accessory,
                    mark_size,
                    toggle.mark_stroke,
                    colors.primary,
                    rtl,
                ),
                // Drawn at rest: the row, not the track, is the control.
                Accessory::Switch(on) => crate::switch::track(
                    *on,
                    self.disabled,
                    crate::ControlSize::Medium,
                    if *on { 1. } else { 0. },
                    rtl,
                    None,
                    cx,
                    |thumb| thumb,
                )
                .into_any_element(),
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .child(content)
                .refine_style(&resolve(ListPart::Accessory))
        });

        // The line under the row, from where the text starts on an inset list.
        let separator = match (inherited.separators, inherited.last) {
            (Separators::None, _) | (_, true) => None,
            (Separators::Full, false) => Some(px(0.)),
            (Separators::Inset, false) => Some(
                lists.row_padding_x
                    + if has_leading {
                        lists.leading_size + lists.row_gap
                    } else {
                        px(0.)
                    },
            ),
        };
        let separator = separator.map(|inset| {
            div()
                .absolute()
                .bottom_0()
                .right_0()
                .left_0()
                .when(rtl, |this| this.mr(inset))
                .when(!rtl, |this| this.ml(inset))
                .h(lists.separator_width)
                .bg(colors.border)
                .refine_style(&resolve(ListPart::Separator))
        });

        let label = self
            .accessibility_label
            .clone()
            .or_else(|| self.title.clone());
        let clickable = self.on_click.is_some() || swipeable;
        // (set role, switch accessory, clickable) → the row's role. Add a row kind with a row.
        let role = match (self.role, switched, clickable) {
            (Some(role), _, _) => role,
            (None, Some(_), _) => Role::Switch,
            (None, None, true) => Role::Button,
            (None, None, false) => Role::ListItem,
        };
        let surface = div()
            .id("row")
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(lists.row_gap)
            .min_h(lists.row_min_height.max(size.min_touch_target))
            .px(lists.row_padding_x)
            .py(lists.row_padding_y)
            .bg(background)
            .border(size.focus_ring_width)
            .border_color(transparent_black())
            .when(self.active && window.last_input_was_keyboard(), |this| {
                this.refine_style(&ring_look)
            })
            .left(px(offset))
            .children(leading)
            .child(div().flex_grow(1.).min_w_0().child(text))
            .children(trailing)
            .children(accessories)
            .children(self.reorder.clone().map(|reorder| {
                grip(
                    reorder,
                    resolve(ListPart::Handle),
                    colors.muted_foreground,
                    lists.row_gap,
                )
            }))
            // G27: the pill on the selected row's leading edge.
            .when(selected && pill, |this| {
                this.child(selection_pill(
                    colors.primary,
                    &resolve(ListPart::SelectionPill),
                ))
            })
            .children(separator);
        let surface = apply_part(
            &parts,
            ListPart::Row,
            surface,
            &states,
            &pressed,
            Some(GROUP.into()),
        );
        // After the part's style, so the ink takes the row's final corners.
        let surface = pressable(
            surface,
            (self.id.clone(), "ink"),
            Some(hovered),
            focus.is_focused(window),
            window,
            cx,
        );

        // The actions a swipe reveals, behind the surface, as wide as the row has moved.
        let accessibility_id = self.accessibility_id.clone();
        let action_panel = |actions: &Vec<SwipeAction>, right: bool| {
            let shown = match right {
                true => (-offset).max(0.),
                false => offset.max(0.),
            };
            (shown > 0. && !actions.is_empty()).then(|| {
                let state = state.clone();
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .when(right, |this| this.right_0().flex_row_reverse())
                    .when(!right, |this| this.left_0())
                    .w(px(shown))
                    .flex()
                    .overflow_hidden()
                    .children(actions.iter().enumerate().map(|(index, action)| {
                        let (fill, text) = match (action.destructive, action.tint) {
                            (true, _) => (colors.danger, colors.danger_foreground),
                            (false, Some(tint)) => (tint, colors.primary_foreground),
                            (false, None) => (colors.primary, colors.primary_foreground),
                        };
                        let handler = action.handler.clone();
                        let state = state.clone();
                        div()
                            .id(("swipe-action", index))
                            .when_some(accessibility_id.clone(), |this, id| {
                                this.accessibility_id(format!("{id}-action-{index}"))
                            })
                            .role(Role::Button)
                            .aria_label(action.label.clone())
                            .flex()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .px(lists.row_padding_x)
                            .bg(fill)
                            .text_color(text)
                            .typeset(small, scale)
                            .child(action.label.clone())
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                state.update(cx, |state, _| {
                                    state.swipe = Swipe::Closed;
                                    state.offset.set(Point::default());
                                });
                                handler(window, cx);
                            })
                            .refine_style(&resolve(ListPart::Action))
                    }))
            })
        };
        let left_panel = action_panel(left_actions, false);
        let right_panel = action_panel(right_actions, true);

        // Touch: compete for a horizontal drag, so a vertical pan still scrolls the list (the behaviour table's
        // touch slop decides who wins) and a tap stays a tap.
        let touch_layer = swipeable.then(|| {
            let (state, swipe_transition) = (state.clone(), motion.swipe.clone());
            canvas(
                {
                    let state = state.clone();
                    move |bounds, window, cx| {
                        let width = f32::from(bounds.size.width);
                        if state.read(cx).width != width {
                            state.update(cx, |state, _| state.width = width);
                        }
                        window.insert_hitbox(bounds, HitboxBehavior::Normal)
                    }
                },
                move |_, hitbox, window, _| {
                    let (state, swipe_transition) = (state.clone(), swipe_transition.clone());
                    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                        if !phase.bubble() {
                            return;
                        }
                        let hit = hitbox.is_hovered(window);
                        let now = cx.background_executor().now();
                        let current = Holder::current(window);
                        state.update(cx, |state, cx| {
                            let holder = match state.touch {
                                SwipeTouch::Idle => None,
                                SwipeTouch::Offered(by) | SwipeTouch::Won { by, .. } => Some(by),
                            };
                            match (event.phase, event.start, state.swipe) {
                                (TouchPhase::Started, TouchDragStart::Down, _) => {
                                    let open = holder.is_none_or(|holder| !holder.blocks(window));
                                    if hit && open && !window.default_prevented() {
                                        window.compete_for_touch_drag(TouchDragKind::Horizontal);
                                        state.touch = SwipeTouch::Offered(current);
                                    }
                                }
                                (
                                    TouchPhase::Started,
                                    TouchDragStart::PastSlop(TouchDragKind::Horizontal),
                                    resting,
                                ) if state.touch == SwipeTouch::Offered(current) => {
                                    cx.stop_propagation();
                                    let from = resting.rest(&geometry, direction);
                                    state.offset.track(point(px(from), px(0.)), now);
                                    // The slop already travelled: measure from where the drag won.
                                    state.swipe = Swipe::Dragging { from, drag: 0. };
                                    state.touch = SwipeTouch::Won {
                                        by: current,
                                        at: event.position,
                                    };
                                }
                                (TouchPhase::Moved, _, Swipe::Dragging { from, .. })
                                    if holder == Some(current) =>
                                {
                                    cx.stop_propagation();
                                    let won_at = match state.touch {
                                        SwipeTouch::Won { at, .. } => at,
                                        SwipeTouch::Idle | SwipeTouch::Offered(_) => {
                                            event.start_position
                                        }
                                    };
                                    let drag = f32::from(event.position.x - won_at.x);
                                    state.swipe = Swipe::Dragging { from, drag };
                                    let across = event.position.y - won_at.y;
                                    state
                                        .offset
                                        .track(point(px(geometry.offset(from, drag)), across), now);
                                    cx.notify();
                                }
                                (
                                    TouchPhase::Ended | TouchPhase::Cancelled,
                                    _,
                                    Swipe::Dragging { from, drag: moved },
                                ) if holder == Some(current) => {
                                    cx.stop_propagation();
                                    // Release where it is to read the release velocity, then head where it settles
                                    // (the velocity carries into that motion).
                                    let held = state.offset.value();
                                    state
                                        .offset
                                        .release(Release::To(held, swipe_transition.clone()), now);
                                    let velocity = state.offset.velocity();
                                    let (velocity, across) =
                                        (f32::from(velocity.x), f32::from(velocity.y));
                                    let offset = geometry.offset(from, moved);
                                    let settle = geometry.settle(from, offset, velocity, across);
                                    let (next, to) = match settle {
                                        Settle::Full { right } => {
                                            // Off to the right runs the actions on the left.
                                            let side = side_on(!right, direction);
                                            (
                                                Swipe::Triggered(side),
                                                Swipe::Triggered(side).rest(&geometry, direction),
                                            )
                                        }
                                        Settle::Rest(0.) => (Swipe::Closed, 0.),
                                        Settle::Rest(to) => {
                                            (Swipe::Open(side_on(to < 0., direction)), to)
                                        }
                                    };
                                    state.swipe = next;
                                    state.touch = SwipeTouch::Idle;
                                    state
                                        .offset
                                        .to(point(px(to), px(0.)), swipe_transition.clone());
                                    cx.notify();
                                }
                                _ => {}
                            }
                        });
                    });
                },
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0()
        });

        let close = {
            let (state, transition) = (state.clone(), motion.swipe.clone());
            move |cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.swipe = Swipe::Closed;
                    state.offset.to(Point::default(), transition.clone());
                    cx.notify();
                })
            }
        };
        let slot = self.reorder.clone().map(|reorder| {
            canvas(
                move |bounds, _, cx| {
                    let mut place = bounds;
                    place.origin.y -= px(shift);
                    if let Some(slot) = reorder
                        .state
                        .read(cx)
                        .slots
                        .borrow_mut()
                        .get_mut(reorder.index)
                    {
                        *slot = Some(place);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .top_0()
            .left_0()
        });
        let row = div()
            .id(self.id.clone())
            .group(GROUP)
            .relative()
            .top(px(shift))
            .when(dragged, |this| this.shadow(cx.theme().shadow.md.clone()))
            .overflow_hidden()
            .role(role)
            .when_some(self.accessibility_id.clone(), |this, id| {
                this.accessibility_id(id)
            })
            .when_some(label, |this, label| this.aria_label(label))
            .when_some(self.subtitle, |this, subtitle| {
                this.aria_description(subtitle)
            })
            .when_some(value, |this, value| this.aria_value(value))
            .when_some(switched, |this, on| {
                this.aria_toggled(if on { Toggled::True } else { Toggled::False })
            })
            .when_some(self.selected, |this, selected| this.aria_selected(selected))
            .when_some(self.list_focus.filter(|_| self.active), |this, list| {
                this.aria_active_descendant_for(&list)
            })
            // A list row is a Tab stop; a virtual list's option is not (the list is), but takes focus while its
            // context menu opens and closes, so the menu's keys and focus return reach it.
            .when(interactive, |this| {
                this.track_focus(&focus.clone().tab_stop(self.role.is_none()))
            })
            .map(|this| apply_pointer(&parts, ListPart::Row, this, &ring, None))
            .children(left_panel)
            .children(right_panel)
            .child(surface)
            .children(touch_layer)
            .children(slot)
            .refine_style(&self.style)
            .when(interactive, |this| {
                let state = state.clone();
                this.on_hover(move |hovered, window, cx| {
                    if *hovered && hover_by_touch(window) {
                        return;
                    }
                    state.update(cx, |state, _| state.hovered = *hovered);
                    window.refresh();
                })
            })
            .when(open, |this| {
                let close = close.clone();
                this.on_mouse_down_out(move |_, _, cx| close(cx))
            })
            .map(|this| match (activity, self.on_click) {
                (Activity::Interactive, Some(on_click)) => {
                    let close = close.clone();
                    this.on_click(move |event, window, cx| {
                        // A tap on a row with its actions showing closes them (Swipeable's `shouldEnableTap`).
                        if open {
                            close(cx);
                            return;
                        }
                        on_click(event, window, cx)
                    })
                }
                (Activity::Disabled, _) => this.on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                }),
                (Activity::Interactive | Activity::Static, _) => this,
            });

        // Every swipe action is also a context-menu item (right click, long press, Shift+F10 or the Menu key, a
        // screen reader's "show context menu") and a screen reader's custom action.
        let actions: Vec<SwipeAction> = self
            .leading_actions
            .into_iter()
            .chain(self.trailing_actions)
            .collect();
        let row = match self.reorder.clone() {
            Some(reorder) => move_by_keys(row, reorder),
            None => row,
        };
        if actions.is_empty() || activity == Activity::Disabled {
            return row
                .a11y_disabled(activity == Activity::Disabled)
                .into_any_element();
        }
        let row = row.on_a11y_action(Action::ShowContextMenu, {
            let focus = focus.clone();
            move |_, window, cx| {
                window.focus(&focus, cx);
                window.dispatch_action(Box::new(ShowContextMenu), cx);
            }
        });
        // And natively, as the screen reader's own actions on the row (patch 0120): TalkBack's and VoiceOver's
        // actions menus, AT-SPI actions, buttons on the web.
        let row = actions
            .iter()
            .enumerate()
            .fold(row, |row, (index, action)| {
                let handler = action.handler.clone();
                row.aria_custom_action(index as i32, action.label.clone(), move |window, cx| {
                    handler(window, cx)
                })
            });
        ContextMenu::new(ElementId::Name(format!("{}-actions", self.id).into()))
            .items(actions.into_iter().enumerate().map(|(index, action)| {
                let handler = action.handler.clone();
                let item = MenuItem::new(action.label.clone())
                    .on_select(move |window, cx| handler(window, cx));
                let item = match &self.accessibility_id {
                    Some(id) => item.accessibility_id(format!("{id}-menu-{index}")),
                    None => item,
                };
                match action.destructive {
                    true => item.danger(),
                    false => item,
                }
            }))
            .child(row)
            .into_any_element()
    }
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
pub(crate) mod reorder_tests;
