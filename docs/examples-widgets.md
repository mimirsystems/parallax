# Examples: widgets

Part of [examples.md](examples.md). [examples/widgets](../examples/widgets/) is the demo of
[parallax-widgets](widgets.md) and the app of the per-widget checks
([widgets-checks.md](widgets-checks.md)). One crate, every target, entry points as hello's
([examples.md](examples.md#hello)): `main.rs` on desktop and iOS, `android_main!` on Android, `start` on the web
(hello's Noto Sans, since a browser gives GPUI no fonts).

## Layout

The window's content sits in parallax-widgets' `Root` (overlays draw above it) and inside the safe area on every
side (`window.insets().safe_area`: status bar, home indicator, cutouts). On top: the tab list, one tab per row of
`SCREENS` in [screens.rs](../examples/widgets/src/screens.rs), then the **Dark theme** switch, which sets
the look's theme in `Light | Dark` for the behaviour row ([widgets-theme.md](widgets-theme.md)), with the OS's live
accent (an "Accent" chip, `system-accent`) and label swatch (`system-label`) beside it
([system-colors.md](system-colors.md)), then the shown screen. Opening
a tab focuses the screen's first control, so a keyboard user lands on it; Tab and Shift-Tab move focus.

| Tab | Screen | Widgets |
|---|---|---|
| Buttons | `screen-buttons` | "Save" (`button-save`) counts presses into a polite live status (`button-status`); "Details" (`popover-trigger`) opens a popover (dialog node `popover`) whose content (`popover-body`) has "Close" (`popover-close`); Escape closes it too |
| Text field | `screen-text-field` | the "Name" field (`field-name`), parallax-widgets' `TextField` |
| Select | `screen-select` | "Fruit" (`select-fruit`, list `select-fruit-listbox`: Cherry chosen, Blueberry disabled) and "Language" (`combobox-language`, its field `combobox-language-field`, list `combobox-language-listbox`, clear button `combobox-language-clear`) and "City" (`select-city`: grouped by region, each with its country, Nairobi chosen, clear button `select-city-clear`) |
| Overlays | `screen-overlays` | "Bold" (`button-bold`) has a tooltip (`tooltip-bold`); "Edit" (`menu-edit-button`) opens a menu (`menu-edit`: `menu-cut`, the `menu-wrap` check row, the `menu-share` submenu with `menu-mail`); "Delete" (`dialog-open`) opens an alert dialog (`dialog-delete`: `dialog-cancel`, `dialog-confirm`); "Filters" (`sheet-open`) a bottom sheet (`sheet-filters`: `sheet-done`); "Details" (`details-open`) a half and full height sheet (`sheet-details`: its grabber `sheet-details-grabber`, the `sheet-note` field, 30 rows, `details-save`, the close button `sheet-details-close`). What each did shows in the live status `overlay-status` |
| Dates | `screen-dates` | "Pick a date" (`date-picker`, its calendar `date-picker-calendar`) and an inline calendar (`calendar`: `calendar-prev`, `-month`, `-year`, `-next`, grid `calendar-grid-0`, days `calendar-YYYY-MM-DD`), both on 7 September 2026 |
| Controls | `screen-controls` | "Wi-Fi" switch with its label first (`switch-wifi`), "All files" check box starting mixed (`checkbox-files`), the "Size" radio group owning its selection (`radio-size`: `radio-small`, `radio-medium`, `radio-large`), the "Volume" slider with value text "2 of 10" (`slider-volume`) |
| Lists | `screen-lists` | a settings list (`lists-settings` in the scroll view `lists-scroll`: `row-airplane` with its `switch-airplane`, `row-bluetooth` with a value and chevron, `row-model`), the "Lisbon trip" card (`card-trip`), avatars (`avatars-team`, `avatar-jason`), and the virtual inbox (`inbox`, rows `mail-<id>` with Delete and Archive swipe actions, menu items `mail-<id>-menu-<n>`, refresh button `inbox-refresh`; type to find, Alt+Up/Down reorders), the reorderable favourites (`section-favourites`, rows `fav-home`, `fav-work`, `fav-gym`: a grip, Alt+Up/Down, Move up/down actions); scrollbars on the scroll view and the inbox. What each did shows in the live status `lists-status` |
| Feedback | `screen-feedback` | "Show toast" (`toast-show`: an info toast `toast-saved`, up until closed, its close button `toast-saved-close`), "Show error" (`toast-error`: a danger toast with Retry), "Upload" (`toast-upload`: a loading toast that becomes a success); the "Upload" bar (`progress-upload`) that "Step" (`progress-step`) fills by a quarter, an endless bar (`progress-busy`), both spinner looks (`spinner-circular`, `spinner-spokes`), a loading card's skeleton (`skeleton-card`), "Inbox" (`badge-inbox`) with a "3 unread" badge it clears |
| Colour | `screen-color` | the "Accent" colour picker (`color`: area `color-area` with `color-saturation` and `color-brightness`, `color-hue`, `color-alpha`, the hex field `color-hex`, swatches `color-swatches` with `color-swatch-0`…`3`: Red, Green, Blue, Yellow), starting on #3366CC; the live status `color-status` shows its hex; below, the OS's system colours (`system-colors`: a swatch and hex per role, then the contrast) |
| Gallery | `screen-gallery` | every widget in its static states for the look screenshots ([looks-checks.md](looks-checks.md)), nothing focused: buttons per variant (`gallery-button-primary`, `-secondary`, `-outline`, `-ghost`, `-danger`) and disabled (`gallery-button-disabled`), switches (`gallery-switch-off`, `-on`, `-disabled`), check boxes (`gallery-checkbox-unchecked`, `-checked`, `-mixed`, `-disabled`), radios (`gallery-radio`: `gallery-radio-a` chosen, `-b`), a slider at 40 (`gallery-slider`), a bar at 60 % (`gallery-progress`) |
| Materials | `screen-materials` | two material shaders of the demo's own ([materials.rs](../examples/widgets/src/materials.rs), [material-shaders.md](material-shaders.md)): "Ripple" (`material-ripple`), a button whose surface part is a ripple spreading from its centre when pressed, and "Level" (`material-level`, "6 of 10"), a slider whose track part is a gradient over the coloured stripes behind it. Where the GPU draws no backdrops (or a shader fails) the parts draw their fallback colour |
| Navigation | `screen-navigation` | the "View" segmented control (`nav-view`: `nav-view-segment-0`…`2`), the "Sections" tabs (`nav-tabs-list`, `nav-tabs-tab-0`…`2`, panels `nav-tabs-panel-N`), and a frame with two tab stacks behind the "Tabs" bar (`nav-bar`: `nav-bar-item-0` Feed, `-1` Inbox with a badge): Feed's app bar (`feed-title`) collapses its large title over a long list and "Open details" (`feed-open`) pushes a page whose app bar (`detail-title`) has Back (`detail-back`); Inbox's app bar is `inbox-title`. Tab reaches the segmented control after the theme switch |

Every node has a stable id, given as its GPUI id and its `accessibility_id` (`node(id)` in
[lib.rs](../examples/widgets/src/lib.rs), `.accessibility_id(id)` on a widget), which the check table and every
platform dump find it by.

## Adding a screen or widget

1. Draw it in its screen function in screens.rs (a new screen: a `SCREENS` row, its function, its state in
   `Screens`); give every node an id.
2. Add its rows to [a11y/expected.json](../examples/widgets/a11y/expected.json): node rows with `"screen": "<tab
   id>"` and one check row per input kind ([widgets-checks.md](widgets-checks.md#the-table)).
3. `cargo test -p widgets`.

## Launch options

`--look <name>` (parallax-looks' `LOOKS` table, re-exported by [options.rs](../examples/widgets/src/options.rs): `neutral`,
`matter`, `liquid27`, `laptop-liquid27`, `doors11`, `donux`) and `--appearance light|dark` pick the theme it opens in; the switch then keeps the look. Desktop and iOS
take them on the command line (`cargo run -p widgets -- --appearance dark`, `xcrun simctl launch <udid> <id> --look
neutral`), the web as the page's query (`?look=neutral&appearance=dark`), Android as intent extras (`am start --es
look neutral --es appearance dark`). A wrong option logs an error and opens no window.

`--page <name>` opens one page of [catalogue.rs](../examples/widgets/src/catalogue.rs) in place of the tabs: the
twin of the GTK reference app's page of the same name, under its ids, so a look is measured against the OS's own
widgets ([looks-donux.md](looks-donux.md)). Overlay pages (alert, sheet, toast) open theirs with the window.
`--page type-space` is Parallax's own: every text role, prose and the spacing steps per density
([widgets-typography.md](widgets-typography.md), [widgets-space.md](widgets-space.md)); so is `--page layout`, the
layout containers in a `Split` ([widgets-layout.md](widgets-layout.md)), `--page fluid`, the generic controls at
three column widths with long labels and a baseline guide ([widgets-fluid.md](widgets-fluid.md)), and `--page scaffold`,
a whole app shell: flexible title, scrolling Sections, tab bar, a drawer that a finger swipe from the left edge drags
open, a reply field near the bottom for the keyboard ([widgets-scaffold.md](widgets-scaffold.md)). `--page grid`
reflows cards in an `AutoGrid` ([widgets-grid.md](widgets-grid.md)); `--page shell` switches a `NavigationShell` from tab
bar to rail to sidebar across 600 and 840 px ([widgets-navigation-shell.md](widgets-navigation-shell.md)).

## Running it

As hello ([examples-run.md](examples-run.md)), from `examples/widgets`: `cargo run -p widgets` or `cargo parallax
run [linux|macos|windows|web|android|ios]`. Logs (`widgets: window open`, `widgets: screen <tab>`): stderr on
desktop and iOS, logcat tag `parallax` on Android, the console on the web.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
