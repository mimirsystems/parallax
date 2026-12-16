# Navigation

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The generic tabs, tab bar and app bar are overlay widgets: an `OverlayState` of one `OverlayKind`, drawn by
`ElasticOverlay`. Their text is the state's `content`; subscribe to the state for `OverlayEvent::Chosen(i)`. Sizes
and feel come from `theme.parts.tabs`, `.tab_bar` and `.app_bar`; `.metrics(…)` and `.tuning(…)` override them for
one widget.

Tabs switch panels; one indicator travels between them, and the arrow keys move it:

```rust demo=tabs
fn demo_tabs(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let sections = window.use_keyed_state("sections", cx, |_, cx| {
        let mut tabs = OverlayState::new(OverlayKind::Tabs, cx);
        tabs.content.items = vec!["Overview".into(), "Specs".into(), "Reviews".into()];
        tabs.content.lines = vec!["A light, fast laptop".into(), "16 GB, 1 TB".into(), "Loved by its owners".into()];
        tabs
    });
    ElasticOverlay::new(&sections).label("Sections")
}
```

`ElasticSegmented` picks one of a few choices; its state is a `ChoiceState` over a `SegmentedModel`:

```rust demo=segmented
fn demo_segmented(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::choice_kit::ChoiceState};
    use parallax::widgets::segmented::elastic::{ElasticSegmented, SegmentedModel};
    let view = window.use_keyed_state("view", cx, |_, cx| ChoiceState::new(|t| SegmentedModel::new(3, 0, t), cx));
    ElasticSegmented::new(&view, ["Day", "Week", "Month"].map(SharedString::from).to_vec())
}
```

The tab bar is the bottom bar: icons from parallax-icons, labels from `content.items`, and one capsule that travels:

```rust demo=tab_bar
fn demo_tab_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let tabs = window.use_keyed_state("tabs", cx, |_, cx| OverlayState::new(OverlayKind::TabBar, cx));
    ElasticOverlay::new(&tabs).label("Sections")
}
```

The app bar is the top bar: its large title collapses as the content under it scrolls:

```rust demo=app_bar
fn demo_app_bar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let bar = window.use_keyed_state("inbox-bar", cx, |_, cx| OverlayState::new(OverlayKind::AppBar, cx));
    ElasticOverlay::new(&bar).label("Inbox")
}
```

`AppBar::flexible_title(FlexibleTitle::default())` gives the OS looks' `AppBar` one title that shrinks from 1.5
times its toolbar size into the toolbar as the content scrolls (Flutter's `FlexibleSpaceBar`):

```rust demo=flexible_title
fn demo_flexible_title(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::ScrollHandle, prelude::*, widgets::*};
    let scroll = window.use_keyed_state("mail-scroll", cx, |_, _| ScrollHandle::new());
    let scroll = scroll.read(cx).clone();
    div().w(px(320.)).h(px(320.)).flex().flex_col().overflow_hidden()
        .child(AppBar::new("mail").title("Mail").flexible_title(FlexibleTitle::default()).scroll(&scroll).safe_area(false))
        .child(div().id("mail-list").flex_1().overflow_y_scroll().track_scroll(&scroll)
            .children((1..=30).map(|n| div().h(px(44.)).px_3().flex().items_center().child(format!("Message {n}")))))
}
```

## Pages behind the bar

The OS looks' `TabBar` and `AppBar` hold pages: `TabStacks` keeps one page stack per tab, and pages come from the
[navigator](motion.md#pages): `AppBar::navigator(&nav)` adds a back button.

Reference: [docs/widgets-navigation.md](../docs/widgets-navigation.md), [tabs](../docs/widgets-tabs.md),
[elastic overlays](../docs/widgets-elastic-overlays.md).

Next: [Dates and time](widgets-dates.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
