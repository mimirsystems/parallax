# Overlays

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The generic popover and dialog are overlay widgets: an `OverlayState` of one `OverlayKind`, drawn by
`ElasticOverlay`. Their text is the state's `content`; subscribe to the state for `OverlayEvent::Opened(…)` and
`OverlayEvent::Chosen(i)`. Sizes and feel come from `theme.parts.popover` and `.dialog`; `.metrics(…)` and
`.tuning(…)` override them for one widget.

```rust demo=popover
fn demo_popover(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let details = window.use_keyed_state("details", cx, |_, cx| {
        let mut popover = OverlayState::new(OverlayKind::Popover, cx);
        popover.content.title = "Where files go".into();
        popover.content.lines = vec!["Saved files stay".into(), "on this device.".into()];
        popover
    });
    ElasticOverlay::new(&details).label("Details")
}
```

```rust demo=tooltip
fn demo_tooltip(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::{feedback::Live, tooltip::elastic::{ElasticTooltip, TooltipModel}}};
    use parallax::widgets::button::elastic::{ElasticButton, ElasticButtonState, Icon, Variant};
    let bold = window.use_keyed_state("bold", cx, |_, cx| ElasticButtonState::new(Icon::Dot, cx));
    let tip = window.use_keyed_state("bold-tip", cx, |_, _| Live::new(TooltipModel::new));
    let button = ElasticButton::new(&bold, "Bold").icon_only_named("bold").variant(Variant::Secondary);
    ElasticTooltip::new(&tip, button).text("Bold text")
}
```

`ElasticTooltip` wraps its anchor and shows after a short delay on hover, at once on keyboard focus; Escape closes
it. Its state is a `Live<TooltipModel>`; sizes and feel come from `theme.parts.elastic_tooltip`.

## Dialog and sheet

The dialog's trigger opens a scrim and a panel; Tab cycles between its two buttons, and Escape or the scrim closes it.

```rust demo=dialog
fn demo_dialog(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::overlays::{ElasticOverlay, OverlayKind, OverlayState}};
    let delete = window.use_keyed_state("delete", cx, |_, cx| {
        let mut dialog = OverlayState::new(OverlayKind::Dialog, cx);
        dialog.content.action = "Delete…".into();
        dialog.content.title = "Delete the file?".into();
        dialog.content.lines = vec!["This cannot be undone.".into()];
        dialog.content.items = vec!["Cancel".into(), "Delete".into()];
        dialog
    });
    ElasticOverlay::new(&delete).label("Delete the file?")
}
```

A bottom sheet has no generic widget yet: the OS looks' `Dialog`, shown with `Modals::open`, makes one with
`.sheet(Placement::Bottom)` and `.detents([Detent::MEDIUM, Detent::LARGE])` (`.alert()` makes an alert;
`.on_close(|reason, _, cx| …)` gets a `CloseReason`). These open in `Root` ([Widgets](widgets.md)).

```rust demo=sheet
fn demo_sheet(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    Button::new("filters").child("Filters").on_click(|_, window, cx| {
        let opened = Modals::open(window, cx, |dialog: Dialog, _, _| {
            dialog
                .sheet(Placement::Bottom)
                .detents([Detent::MEDIUM, Detent::LARGE])
                .title("Filters")
                .child("Drag the handle down to close.")
        });
        if let Err(error) = opened {
            log::error!("cannot open the sheet: {error}");
        }
    })
}
```

## Toast

`ElasticToast` is a card over a `Live<ToastModel>`: `ToastInput::Show` raises it from the edge, a swipe or Escape
puts it away, and `ToastInput::Hide` is the app's timer. `ToastInput::Status(…)` crossfades its colour and icon
(`Status` is `Neutral`, `Info`, `Success`, `Warning` or `Danger`). Sizes and feel come from `theme.parts.elastic_toast`.

```rust demo=toast
fn demo_toast(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::{feedback::Live, toast::elastic::{ElasticToast, ToastInput, ToastModel}}};
    use parallax::widgets::button::elastic::{ButtonClicked, ElasticButton, ElasticButtonState, Icon, Variant};
    let show = window.use_keyed_state("show-toast", cx, |_, cx| ElasticButtonState::new(Icon::Check, cx));
    let toast = window.use_keyed_state("saved", cx, |_, cx| {
        // A click shows the toast; a swipe or Escape puts it away.
        cx.subscribe(&show, |toast: &mut Live<ToastModel>, _, _: &ButtonClicked, cx| toast.input(ToastInput::Show, cx))
            .detach();
        Live::new(|t| ToastModel::new(false, t))
    });
    div().flex().flex_col().items_center().gap_4()
        .child(ElasticButton::new(&show, "Show toast").variant(Variant::Primary))
        .child(ElasticToast::new(&toast).message("Saved to this device"))
}
```

The OS looks' `Toasts::show` queues toasts with timeouts, actions and promises. For the operating system's own
alert, sheet and menu, see [System UI](system.md).

Reference: [overlays](../docs/widgets-overlays.md), [elastic overlays](../docs/widgets-elastic-overlays.md),
[dialog](../docs/widgets-dialog.md), [toast](../docs/widgets-toast.md).

Next: [Lists](widgets-lists.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
