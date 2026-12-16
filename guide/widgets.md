# Widgets

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** the everyday controls, ready to use, and made of the same parts [you get to build your own](make-a-widget.md).
Take them as they are, [restyle them](widgets-hackable.md), or use them as examples.

They hold behaviour only; every look comes from a [theme](theming.md) given as data. Keyboard follows WAI-ARIA, touch
works through GPUI's touch-to-mouse, screen readers read the [accessibility tree](accessibility.md), and every open and
close runs on [motion](motion.md).

The pages show the generic widgets: `ElasticSlider`, `ElasticSwitch` and the rest, or a widget's `elastic` module
(`calendar::elastic`). Every number they draw with is a field you can change, app-wide in `theme.parts` or per
instance with `.metrics(..)` and `.tuning(..)` ([restyle ours](widgets-hackable.md)). The OS
[looks](looks.md) dress the older styled widgets (`Button`, `Switch`, `Slider`, …).

## Start-up, once per process

```rust
parallax::widgets::init(cx);                                    // key bindings, popup registry, focus traps
let row = parallax::platform::behaviour::current_behaviour()?;  // this target's behaviour row
Theme::neutral(Appearance::Light, &row).set(cx);                // no silent default: the app picks
```

A window that shows overlays (popover, menu, dialog, toast) wraps its view in `Root`:

```rust
cx.open_window(WindowOptions::default(), |window, cx| {
    let view = cx.new(|_| MyView);
    cx.new(|cx| Root::new(view, window, cx))
})
.detach_and_log_err(cx); // windows open asynchronously; dropping the task cancels the request
```

## Pages

| Family | Widgets |
|---|---|
| [Buttons](widgets-buttons.md) | `ElasticButton` |
| [Toggles](widgets-toggles.md) | `ElasticSwitch`, `ElasticCheckbox`, `ElasticRadioGroup` |
| [Sliders and progress](widgets-sliders.md) | `ElasticSlider`, `ElasticProgress`, `ElasticSpinner` |
| [Text input](widgets-text.md) | `ElasticField` |
| [Select, combobox, menu](widgets-select.md) | `ElasticSelect`, `ElasticCombobox`, `menu::elastic` |
| [Overlays](widgets-overlays.md) | `popover::elastic`, `ElasticTooltip`, `dialog::elastic`, `ElasticToast`, `ElasticBanner` |
| [Lists](widgets-lists.md) | `ElasticList`, `ElasticVirtualList`, `ElasticCard`, `ElasticAvatar` |
| [Navigation](widgets-navigation.md) | `tabs::elastic`, `ElasticSegmented`, `tab_bar::elastic`, `app_bar::elastic` |
| [Dates and time](widgets-dates.md) | `calendar::elastic`, `date_picker::elastic`, `time_field::elastic` |
| [Colour picker](widgets-color.md) | `color_picker::elastic` |

Also in the crate: `ElasticButtonGroup`, `ElasticSplitButton`, `ElasticSpinButton`, `ElasticSearchBar`,
`ElasticBadge`, `ElasticSkeleton`, `ElasticLevelBar`, `time_dial::elastic`, `navigation_drawer::elastic`, and the
containers `ElasticScroll`, `ElasticCarousel`, `ElasticExpander`, `ElasticRefresh`, `ElasticSwipe`
([widgets reference](../docs/widgets.md)).

API: [docs.rs/parallax-widgets](https://docs.rs/parallax-widgets), [api/parallax-widgets.txt](../api/parallax-widgets.txt).

Next: [Theming](theming.md), [Buttons](widgets-buttons.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
