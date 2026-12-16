# parallax-widgets

[`parallax-widgets`](../crates/widgets) holds Parallax's everyday widgets,
re-exported by the facade as `parallax::widgets`. Behaviour is ported from GPUI Kit's `gpui-base`
(longbridge/gpui-kit @ 57db94a, Apache-2.0; [ledger](../third_party/gpui-kit/PORTED.md)). Each widget's look comes from a
theme the app supplies as data. Keyboard follows the WAI-ARIA Authoring Practices, touch goes through GPUI's touch to
mouse, screen readers read GPUI's AccessKit tree ([a11y-core.md](a11y-core.md)), and every open and close runs on
[parallax-motion](motion.md).

| Module | What it is | Doc |
|---|---|---|
| [`tree`](../crates/widgets/src/tree.rs) | The virtualized tree view: folders, selection, arrow keys, the themed row | [tree.md](tree.md) |
| [`i18n`](../crates/widgets/src/i18n.rs) | `Language` (the OS's, changeable live), the widgets' text per language, numbers, dates and units | [i18n.md](i18n.md) |
| [`theme`](../crates/widgets/src/theme.rs), [`theme_tokens`](../crates/widgets/src/theme_tokens.rs) | `Theme`: colour, size, radius, shadow, motion and material tokens; the neutral preset | [widgets-theme.md](widgets-theme.md) |
| [`root`](../crates/widgets/src/root.rs), [`popup`](../crates/widgets/src/popup.rs), [`positioner`](../crates/widgets/src/positioner.rs), [`focus_trap`](../crates/widgets/src/focus_trap.rs) | The overlay layer, anchored popups, placement, focus traps | [widgets-overlays.md](widgets-overlays.md) |
| [`button`](../crates/widgets/src/button.rs) | `Button`: variants, sizes, touch target, hover motion | [widgets-button.md](widgets-button.md) |
| [`popover`](../crates/widgets/src/popover.rs) | `Popover`: trigger plus a non-modal dialog | [widgets-overlays.md](widgets-overlays.md) |
| [`slider`](../crates/widgets/src/slider.rs) | `Slider`, `SliderState`, `ValueMapping` | [widgets-slider.md](widgets-slider.md) |
| [`color_picker`](../crates/widgets/src/color_picker.rs) | `ColorPicker`, `ColorPickerState`: area, hue and alpha sliders, hex field, swatches; `theme.color_picker` | [widgets-color-picker.md](widgets-color-picker.md) |
| [`switch`](../crates/widgets/src/switch.rs), [`checkbox`](../crates/widgets/src/checkbox.rs), [`radio`](../crates/widgets/src/radio.rs) | `Switch`, `Checkbox`, `Radio`, `RadioGroup` | [widgets-toggles.md](widgets-toggles.md) |
| [`calendar`](../crates/widgets/src/calendar.rs), [`date_picker`](../crates/widgets/src/date_picker.rs) | `Calendar` (day, month, year views; single or range; bounds) and `DatePicker` (trigger or typed fields plus a popover holding the calendar; clear, presets) | [widgets-calendar.md](widgets-calendar.md), [widgets-date-picker.md](widgets-date-picker.md) |
| [`time_field`](../crates/widgets/src/time_field.rs), [`date_field`](../crates/widgets/src/date_field.rs) | `TimeField` and `DateField`: segmented entry, a spin button per segment | [widgets-time-field.md](widgets-time-field.md) |
| [`time_dial`](../crates/widgets/src/time_dial.rs), [`navigation_drawer`](../crates/widgets/src/navigation_drawer.rs), [`search_bar`](../crates/widgets/src/search_bar.rs), [`bottom_app_bar`](../crates/widgets/src/bottom_app_bar.rs), [`button_group`](../crates/widgets/src/button_group.rs), [`floating_toolbar`](../crates/widgets/src/floating_toolbar.rs) | Material 3 pieces: `TimeDial` (Flutter's clock dial), `NavigationDrawer`, `SearchBar` over a `TextField`, `BottomAppBar`, `ButtonGroup` and `FloatingToolbar` (Expressive) | [time dial](widgets-time-dial.md), [drawer](widgets-navigation-drawer.md), [search bar](widgets-search-bar.md), [navigation](widgets-navigation.md), [button group](widgets-button-group.md), [toolbar](widgets-floating-toolbar.md) |
| [`select`](../crates/widgets/src/select.rs), [`combobox`](../crates/widgets/src/combobox.rs), [`select_list`](../crates/widgets/src/select_list.rs); internal `select_root`, `combobox_root` | `Select` (dropdown) and `Combobox` (editable, list autocomplete) | [widgets-select.md](widgets-select.md) |
| [`tooltip`](../crates/widgets/src/tooltip.rs) | `Tooltip`, `TooltipLayer`: a trigger's description, shown on hover, keyboard focus or long press | [widgets-tooltip.md](widgets-tooltip.md) |
| [`menu`](../crates/widgets/src/menu.rs) | `DropdownMenu`, `ContextMenu`, `MenuItem`: menus with submenus, check and radio rows | [widgets-menu.md](widgets-menu.md) |
| [`dialog`](../crates/widgets/src/dialog.rs) | `Modals`, `Dialog`: modal and alert dialogs, sheets | [widgets-dialog.md](widgets-dialog.md) |
| [`scroll_view`](../crates/widgets/src/scroll_view.rs), [`refresh`](../crates/widgets/src/refresh.rs) | `ScrollView`: keyboard scrolling and pull to refresh | [widgets-scroll-view.md](widgets-scroll-view.md) |
| [`list`](../crates/widgets/src/list.rs), [`swipe`](../crates/widgets/src/swipe.rs), [`virtual_list`](../crates/widgets/src/virtual_list.rs) | `List`, `ListSection`, `ListRow` with swipe actions; `VirtualList` | [widgets-lists.md](widgets-lists.md) |
| [`card`](../crates/widgets/src/card.rs), [`avatar`](../crates/widgets/src/avatar.rs) | `Card`, `Avatar`, `AvatarGroup` | [widgets-card-avatar.md](widgets-card-avatar.md) |
| [`app_bar`](../crates/widgets/src/app_bar.rs), [`tab_bar`](../crates/widgets/src/tab_bar.rs) | `AppBar`, `TabBar` (rail, wide rail), `TabStacks`, `ScrollBehavior` | [widgets-navigation.md](widgets-navigation.md), [widgets-wide-rail.md](widgets-wide-rail.md) |
| [`tabs`](../crates/widgets/src/tabs.rs), [`segmented`](../crates/widgets/src/segmented.rs) | `Tabs`, `SegmentedControl` | [widgets-tabs.md](widgets-tabs.md) |
| [`toast`](../crates/widgets/src/toast.rs) | `Toasts`, `Toast`: toasts and snack bars (queue or stack, swipe, live region) | [widgets-toast.md](widgets-toast.md) |
| [`progress`](../crates/widgets/src/progress.rs), [`spinner`](../crates/widgets/src/spinner.rs), [`skeleton`](../crates/widgets/src/skeleton.rs), [`badge`](../crates/widgets/src/badge.rs), [`theme_feedback`](../crates/widgets/src/theme_feedback.rs) | `ProgressBar`, `Spinner` (circular and spokes looks), `Skeleton`, `SkeletonGroup`, `Badge`; `theme.feedback` | [widgets-feedback.md](widgets-feedback.md) |
| [`level_bar`](../crates/widgets/src/level_bar.rs), [`banner`](../crates/widgets/src/banner.rs); internal [`reveal`](../crates/widgets/src/reveal.rs) | `LevelBar` (GtkLevelBar), `Banner` (AdwBanner) | [widgets-feedback.md](widgets-feedback.md) |
| [`expander`](../crates/widgets/src/expander.rs), [`carousel`](../crates/widgets/src/carousel.rs) | `Expander` (AdwExpanderRow), `Carousel`, `CarouselDots` (AdwCarousel) | [widgets-expander-carousel.md](widgets-expander-carousel.md) |
| [`spin_button`](../crates/widgets/src/spin_button.rs), [`split_button`](../crates/widgets/src/split_button.rs) | `SpinButton` (GtkSpinButton), `SplitButton` (AdwSplitButton) | [widgets-spin-split.md](widgets-spin-split.md) |
| [`layout`](../crates/widgets/src/layout/mod.rs), [`space`](../crates/widgets/src/space.rs), [`surface`](../crates/widgets/src/surface.rs), [`typography`](../crates/widgets/src/typography.rs), [`fluid`](../crates/widgets/src/fluid.rs) | `VStack`/`HStack`/`Cluster`, `Section`, `Form`, `Split`, `AutoGrid`, `Divider`; `Space` steps, `SurfaceTier` (`.tier`), `Text` roles, hug or fill | [layout](widgets-layout.md), [form](widgets-form.md), [grid](widgets-grid.md), [space](widgets-space.md), [surface](widgets-surface.md), [type](widgets-typography.md), [fluid](widgets-fluid.md) |
| [`scaffold`](../crates/widgets/src/scaffold.rs), [`navigation_shell`](../crates/widgets/src/navigation_shell.rs), [`adaptive`](../crates/widgets/src/adaptive.rs), [`scrollbar`](../crates/widgets/src/scrollbar.rs), [`inspector`](../crates/widgets/src/inspector.rs) | App shell: `Scaffold`, `NavigationShell`, `SizeClassLayout` and adaptive overlays, `Scrollbars`, the debug layout inspector | [scaffold](widgets-scaffold.md), [shell](widgets-navigation-shell.md), [adaptive](widgets-adaptive.md), [scrollbar](widgets-scrollbar.md), [inspector](inspector.md) |
| [`generic`](../crates/widgets/src/generic.rs), [`zoom_view`](../crates/widgets/src/zoom_view.rs), [`glass`](../crates/widgets/src/glass.rs); Lucide icons in [`parallax-icons`](../crates/icons/src/lib.rs) | Value-in, closure-out widgets (`Button` `.size(ControlSize)`), `ZoomView`, glass groups, the icon set | [generic](widgets-generic.md), [zoom](widgets-zoom.md), [glass](widgets-glass.md), [icons](icons.md) |
| [`state_style`](../crates/widgets/src/state_style.rs) | The styling contract: `State`, `StateStyle`, `StyleSheet` (part × state styles, also each widget's row in the theme sheet `theme.styles`); internal `Customize` (`<Widget>Motion` overrides) | [widgets-styling.md](widgets-styling.md) |
| `actions`, `component_traits`, `styled`, `geometry`, `layout_direction`, `A11yDisabledExt` | Shared helpers: `Confirm`/`Cancel`/`Select*` actions, `Selectable`/`Disableable`, `RoleOverride`, `Placement`, `LayoutDirection` (and its one `mirror` for every RTL flip), disabled semantics | in the code |
| `part_style`, `pointer`, `roving`, [`type_ahead`](../crates/widgets/src/type_ahead.rs), `swipe::Dismiss` | One rule each, shared by every widget: paint-time part styles (`apply_part`), what a touch or pen hover and press mean, moving a highlight (`roving::step`: wrap or stop, pages), type-ahead (a repeated letter cycles; window per widget), Flutter's `Dismissible` release | in the code |

## Start-up

```rust
parallax::widgets::init(cx);                                    // key bindings, popup registry, focus traps
let row = parallax::platform::behaviour::device_behaviour()?;   // this device's behaviour row
Theme::neutral(Appearance::Light, &row).set(cx);               // no silent default: the app picks
// windows that use focus traps or overlay plugins: cx.new(|cx| Root::new(view, window, cx))
```

## How a widget reads the theme

In `render`, `cx.theme()` (`ActiveTheme`) returns the `Theme`; a widget copies out the token groups it needs
(`colors`, `size`, `radius` are `Copy`) and paints with them. A widget never names a colour or size of its own: a
variant or state maps to colour *roles* through one table (`ButtonVariant::colors`), and a size picks a row of
`size.controls` (`ControlSize`). App overrides layer on top in one fixed order: theme look, instance style, part
style, state styles, disabled last ([widgets-styling.md](widgets-styling.md)), and every transition is a field of the
widget's `<Widget>Motion`.

## Adding a widget

1. Port the gpui-base file near-verbatim with the header (AGENTS.md porting rules), a ledger row naming what was
   dropped, and its tests as named rows.
2. Look: read every value from `cx.theme()`; a new role or size goes into `theme_tokens.rs` with a value in the
   neutral preset ([widgets-theme.md](widgets-theme.md)).
3. Motion: hold a `parallax_motion::Motion` in the widget's state, created with `theme.motion.reduce_motion`, moved
   with `theme.motion.open`/`close`/`hover`, sampled while rendering (it asks for frames only while it moves; `to`
   its current target on every render is fine). Bounds kept for the next frame's layout (a stack's offsets, a
   popup's cap) are recorded with [`measure`](../crates/widgets/src/measure.rs), which asks for that frame only
   when they change; the demo's checks fail a screen or row that asks for frames once settled
   ([widgets-checks.md](widgets-checks.md)).
4. Accessibility: a role (`RoleOverride` so the app may change it), a label, state (`aria_expanded`, toggled,
   value), `a11y_disabled(disabled)`; test it through the test platform's tree (`cx.simulate_a11y_activation()`,
   `cx.a11y_tree_updates()`).
5. Tests: keyboard (`simulate_keystrokes`), mouse (`simulate_click`), touch (`TouchEvent`s, see
   `button::tests::tap`), tree; set up with `test_support::init_with_theme`. Run: `cargo test -p parallax-widgets`.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
