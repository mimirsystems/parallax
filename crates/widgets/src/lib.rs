//! Stylable widgets for GPUI: behaviour ported from GPUI Kit's `gpui-base`, every look read from a [`theme`] given as
//! data. See docs/widgets.md.

#![warn(missing_docs)]

// Foundation: theme, overlay infrastructure and shared helpers (docs/widgets-theme.md, docs/widgets-overlays.md).
mod a11y_disabled;
pub mod actions;
pub mod adaptive;
pub mod capsize;
pub mod component_traits;
/// 8-bit colour channels and `#RRGGBB` text: the one rounding rule the colour picker and plugins (an OS colour
/// picker's answer) share.
pub mod color8 {
    pub use crate::color_picker::{from_hex, from_rgba8, to_hex, to_rgba8};
}
pub mod blueprint;
pub mod choice_kit;
pub mod containers;
pub mod fluid;
pub mod focus_trap;
pub mod geometry;
mod global_state;
pub mod i18n;
pub mod icons;
#[cfg(any(debug_assertions, feature = "inspector"))]
pub mod inspector;
pub mod layout;
pub mod layout_direction;
mod measure;
pub mod popup;
pub mod positioner;
pub mod root;
pub mod state_style;
pub mod stroke;
pub mod styled;
pub mod text_field;
pub mod theme;
mod theme_charts;
mod theme_code;
mod theme_diff;
mod theme_dock;
mod theme_rich_text;
mod theme_styles;
mod theme_table;
mod theme_text;
pub mod theme_tokens;
pub mod tree;
mod type_ahead;
pub mod typography;

// Foundation widgets.
pub mod button;
pub mod button_group;
// The generic widgets as value-in, closure-out builders over the elastic ones (docs/widgets-generic.md).
pub mod generic;
pub mod popover;

// Toggles: slider, switch, check box, radio (docs/widgets-toggles.md).
pub mod checkbox;
pub mod overlays;
mod part_draw;
mod part_style;
pub mod part_tokens;
pub mod pickers;
mod pointer;
mod press_track;
pub mod radio;
pub mod slider;
pub mod space;
pub mod spin_button;
pub mod surface;
pub mod switch;
mod toggle_control;
pub mod value_mapping;

// Colour picker (docs/widgets-color-picker.md).
pub mod color_picker;

// Calendar, date picker, time and date fields (docs/widgets-calendar.md, widgets-date-picker.md, widgets-time-field.md).
pub mod calendar;
pub mod date_field;
pub mod date_picker;
pub mod time_dial;
pub mod time_field;

// Select and combobox (docs/widgets-select.md).
pub mod combobox;
mod combobox_root;
pub mod select;
pub mod select_list;
mod select_root;
// Feedback: toast, progress bar, spinner, skeleton, badge (docs/widgets-feedback.md).
mod animate;
pub mod badge;
pub mod banner;
pub mod bottom_app_bar;
pub mod feedback;
pub mod level_bar;
pub mod progress;
mod reveal;
pub mod skeleton;
pub mod spinner;
// androidx's graphics-shapes: rounded polygons and morphs, for the spinner's morph look (docs/widgets-loading.md).
mod shapes;
pub mod split_button;
pub mod theme_feedback;
pub mod toast;
// Overlays lane: tooltip, menu, dialog and sheet.
pub mod dialog;
pub mod menu;
pub mod tooltip;
// Lists and scrolling: scroll view with pull to refresh, list rows and sections, virtual list,
// card, avatar (docs/widgets-lists.md).
pub mod avatar;
pub mod card;
pub mod carousel;
pub mod expander;
pub mod expansion;
pub mod floating_toolbar;
pub mod list;
pub mod refresh;
mod reorder;
pub mod scaffold;
pub mod scroll_view;
pub mod scrollbar;
pub mod swipe;
pub mod theme_lists;
pub mod virtual_list;
pub mod zoom_view;
// Navigation chrome: app bar, tab bar and tab stacks, tabs, segmented control
// (docs/widgets-navigation.md), navigation drawer and search bar (docs/widgets-navigation-drawer.md,
// docs/widgets-search-bar.md).
pub mod app_bar;
pub mod glass;
mod glow;
mod indicator;
mod ink;
pub mod navigation_drawer;
pub mod navigation_shell;
#[cfg(test)]
mod parts_contract;
mod press_morph;
mod roving;
mod scroll_link;
pub mod search_bar;
pub mod segmented;
pub mod tab_bar;
pub mod tabs;

pub use a11y_disabled::A11yDisabledExt;
pub use adaptive::{
    AvailableWidth, NativeOverlay, NativeOverlayAnswer, NativeOverlayRow, OverlayPresentation,
    OverlaySurface, SizeClass, SizeClassLayout, set_native_overlay_presenter,
};
pub use app_bar::{AppBar, AppBarMotion, AppBarPart, FlexibleTitle};
pub use avatar::{Avatar, AvatarGroup, AvatarPart, AvatarSize, AvatarStatus};
pub use badge::{Badge, BadgeContent, BadgeCorner, BadgeMotion, BadgePart};
pub use banner::{Banner, BannerMotion, BannerPart};
pub use bottom_app_bar::{BottomAppBar, BottomAppBarPart};
pub use button::{Button, ButtonMotion, ButtonPart, ButtonVariant};
pub use button_group::{
    ButtonGroup, ButtonGroupKind, ButtonGroupMotion, ButtonGroupPart, ButtonGroupSelection,
};
pub use calendar::{
    Calendar, CalendarEvent, CalendarItemKind, CalendarMotion, CalendarPart, CalendarState,
    CalendarView, Date, DateBounds, DateTime, DayCell, Matcher, Picked,
};
pub use card::{Card, CardMotion, CardPart};
pub use carousel::{
    Carousel, CarouselDots, CarouselEvent, CarouselMotion, CarouselPart, CarouselState,
};
pub use checkbox::{Checkbox, CheckboxState};
pub use color_picker::{
    ColorPicker, ColorPickerEvent, ColorPickerMotion, ColorPickerPart, ColorPickerState,
    ColorPickerTokens,
};
pub use combobox::{Combobox, ComboboxEvent, ComboboxState};
pub(crate) use combobox_root::ComboboxRoot;
pub use component_traits::{Disableable, Selectable};
pub use date_field::{DateField, DateFieldEvent, DateFieldState};
pub use date_picker::{
    DateEntry, DatePicker, DatePickerEvent, DatePickerMotion, DatePickerPart, DatePickerState,
    DatePresetValue, DateRangePreset, Granularity, Panel, PickerPresentation,
};
pub use dialog::{
    CloseReason, DIALOG_PRIORITY, Detent, Dialog, DialogKind, DialogMotion, DialogPart,
    KeyboardBehavior, Modals, Presentation,
};
pub use expander::{Disclosure, Expander, ExpanderMotion, ExpanderPart};
pub use expansion::Expansion;
pub use floating_toolbar::{FloatingToolbar, FloatingToolbarMotion, FloatingToolbarPart};
pub use fluid::Width;
pub use focus_trap::FocusTrapElement;
pub use geometry::Placement;
pub use glass::{GlassGroup, GlassTokens};
pub(crate) use global_state::{DeferredPopover, GlobalState};
pub use jiff;
pub use layout::{
    AutoGrid, Cluster, Divider, DividerTokens, Form, FormControl, FormLink, FormRow, FormTokens,
    HStack, LabelAlign, LayoutTokens, Section, SectionGaps, Spacer, Split, SplitTokens, Stack,
    VStack,
};
pub use layout_direction::LayoutDirection;
pub use level_bar::{
    DEFAULT_OFFSETS, LevelBar, LevelBarMotion, LevelBarPart, LevelMode, LevelOffset,
};
pub use list::{
    Accessory, List, ListMotion, ListPart, ListRow, ListSection, ListStyle, Separators, SwipeAction,
};
pub use menu::{
    ContextMenu, DropdownMenu, MenuBuilder, MenuItem, MenuMotion, MenuOptions, MenuPart, MenuState,
    preview::{MenuPreviewTokens, PreviewOn},
};
pub use navigation_drawer::{NavigationDrawer, NavigationDrawerItem, NavigationDrawerPart};
pub use navigation_shell::{NavigationDestination, NavigationShell, ShellNavigation};
pub use part_tokens::{
    ArrowTokens, CheckDraw, FieldTokens, InkKind, InkRipple, InkTokens, LabelPlacement, MenuOpen,
    PartTokens, PillTokens, PressMorph, RingTokens, ScrollbarArrows, StateLayer, StepperTokens,
    SwitchThumb, TrackTokens,
};
pub use popover::{Popover, PopoverMotion, PopoverPart, PopoverState};
pub use popup::{POPUP_PRIORITY, Popup, follow_active_item, logical_anchor};
pub use positioner::{Align, Positioner, ResolvedPosition, available_size, max_size};
pub use progress::{ProgressBar, ProgressMotion, ProgressPart};
pub use radio::{Radio, RadioGroup};
pub use refresh::RefreshState;
pub use root::{Root, RootPlugin};
pub use scaffold::{Scaffold, ScaffoldTokens, TitleBarFill, WindowChrome, window_corner_radii};
pub use scroll_link::ScrollBehavior;
pub use scroll_view::{
    IndicatorSlot, RefreshHandler, ScrollView, ScrollViewMotion, ScrollViewPart,
};
pub use scrollbar::{
    Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode, ScrollbarMotion, ScrollbarPart,
    Scrollbars,
};
pub use search_bar::{SearchBar, SearchBarPart};
pub use segmented::{SegmentItem, SegmentedControl, SegmentedMotion, SegmentedPart};
pub use select::{RenderValue, Select, SelectEvent, SelectState};
pub use select_list::{
    Filter, RenderItem, SelectItem, SelectMotion, SelectPart, contains, starts_with,
};
pub(crate) use select_root::{SelectRoot, Semantics};
pub use skeleton::{Skeleton, SkeletonGroup, SkeletonMotion, SkeletonPart, SkeletonShape};
pub use slider::{Slider, SliderEvent, SliderMotion, SliderPart, SliderState, SliderValue, Thumb};
pub use space::{Space, SpaceTokens};
pub use surface::{SurfaceTier, SurfaceTokens};
// The generic (neutral) slider, passed by the owner 2026-12-04: the elastic one. The OS looks keep `Slider`.
pub use slider::elastic::{ElasticSlider, ElasticSliderState};
// The generic (neutral) switch, passed by the owner 2026-12-04: the elastic one. The OS looks keep `Switch`.
pub use switch::elastic::{ElasticSwitch, ElasticSwitchState};
// The generic choice widgets (checkbox, radio group, segmented control, button group, split button, spin button):
// the elastic ones, states in `choice_kit::ChoiceState`. The OS looks keep the old ones.
pub use button_group::elastic::ElasticButtonGroup;
pub use checkbox::elastic::ElasticCheckbox;
pub use radio::elastic::ElasticRadioGroup;
pub use segmented::elastic::ElasticSegmented;
pub use spin_button::elastic::ElasticSpinButton;
pub use spin_button::{SpinButton, SpinButtonEvent, SpinButtonPart, SpinButtonState};
pub use spinner::{Spinner, SpinnerMotion, SpinnerPart};
pub use split_button::elastic::ElasticSplitButton;
pub use split_button::{SplitButton, SplitButtonPart};
pub(crate) use state_style::Customize;
pub use state_style::{State, StateStyle, StyleSheet};
pub use stroke::{BorderSide, SideBorders, Sides, Stroke};
pub use styled::{RoleOverride, StyledExt};
pub use swipe::SwipeSide;
pub use switch::Switch;
pub use tab_bar::{TabBar, TabBarItem, TabBarLayout, TabBarMotion, TabBarPart, TabStacks};
pub use tabs::{Activation, TabItem, Tabs, TabsMotion, TabsPart};
pub use theme::{ActiveTheme, Appearance, Theme};
pub use theme_charts::ChartTokens;
pub use theme_code::{CodeStyle, CodeTokens};
pub use theme_diff::DiffTokens;
pub use theme_dock::DockTokens;
pub use theme_feedback::{
    BadgeTokens, FeedbackMotionTokens, FeedbackTokens, ProgressTokens, SkeletonEffect,
    SkeletonTokens, SpinnerLook, SpinnerTokens, Status, StatusColor, StatusColors, ToastTokens,
};
pub use theme_lists::{ListTokens, RefreshRule, RefreshStyle, Trigger};
pub use theme_rich_text::RichTextTokens;
pub use theme_styles::{ThemeStyles, VariantSheet};
pub use theme_table::TableTokens;
pub use theme_text::{TextTokens, TypeStyle, Typeset};
pub use theme_tokens::{
    ColorTokens, ControlMetrics, ControlSize, DialogMetrics, Material, MaterialExt, MaterialTokens,
    MotionTokens, NavMetrics, RadiusTokens, ShadowTokens, SizeTokens, TabBarShape, ToggleMetrics,
};
pub use time_dial::{
    DialMode, TimeDial, TimeDialEvent, TimeDialLabel, TimeDialMotion, TimeDialPart, TimeDialState,
};
pub use time_field::{
    DateOrder, FieldPart, HourCycle, Segment, SegmentCell, SegmentLabel, TimeField, TimeFieldEvent,
    TimeFieldState, TimePrecision,
};
pub use toast::{
    TOAST_PRIORITY, Toast, ToastCloseReason, ToastConfig, ToastIcon, ToastId, ToastMode,
    ToastMotion, ToastPart, ToastSwipe, ToastTimeout, Toasts,
};
pub use toggle_control::{
    LabelSide, ToggleMotion, TogglePart, TouchHold, TouchPointer, on_touch_pointer,
};
pub use tooltip::{TOOLTIP_PRIORITY, Tooltip, TooltipLayer, TooltipMotion, TooltipPart};
pub use typography::{Heading, Numerals, Prose, Text, TextKind};
pub use value_mapping::ValueMapping;
pub use virtual_list::{RowIndex, SelectionMode, VirtualList, VirtualListEvent, VirtualListState};
pub use zoom_view::{ZoomTuning, ZoomView};

use gpui::App;

/// Errors of parallax-widgets: one enum for the crate.
#[derive(Clone, Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A widget or the app read the theme before the app set one with [`Theme::set`].
    #[error("no theme: call Theme::set before opening a window that shows widgets")]
    NoTheme,
    /// The window's root view is not a [`Root`].
    #[error("the window's root view is not a parallax_widgets::Root")]
    NoRoot,
}

/// Binds the widgets' keys and creates the globals their behaviour keeps (open popups, focus traps). Call once at
/// start-up, with [`Theme::set`], before opening a window.
pub fn init(cx: &mut App) {
    // First: composite widgets bind over the field's keys where they hold a field (combobox_root).
    text_field::bind_keys(cx);
    GlobalState::init(cx);
    focus_trap::init(cx);
    root::init(cx);
    #[cfg(any(debug_assertions, feature = "inspector"))]
    inspector::init(cx);
    popover::init(cx);
    select_root::init(cx);
    combobox_root::init(cx);
    spin_button::init(cx);
    select_list::init(cx);
    tooltip::init(cx);
    dialog::init(cx);
    menu::init(cx);
    time_field::init(cx);
    calendar::init(cx);
    date_picker::init(cx);
    scroll_view::init(cx);
    list::init(cx);
    tree::init(cx);
    virtual_list::init(cx);
    toast::init(cx);
}

#[cfg(test)]
mod many_fingers_tests;
#[cfg(test)]
mod test_support;
