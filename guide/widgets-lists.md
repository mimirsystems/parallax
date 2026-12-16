# Lists

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The generic containers live in `parallax::widgets::containers`. Each keeps its motion in a
`ContainerState` made once with the window, over a model: `ContainerState::new(ListModel::new(rows, selected, 0.), cx)`.

`ElasticList`: rows of (title, detail) text; one highlight travels to the selected row, a second follows the pointer.
Arrow keys move the selection; read it back as `list.read(cx).model.selected`.

```rust demo=list
fn demo_list(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::containers::{kit::ContainerState, list::{ElasticList, ListModel}}};
    let rows = [("Wi-Fi", "Home"), ("Bluetooth", "On"), ("Battery", "82%")];
    let list = window.use_keyed_state("settings", cx, |_, cx| ContainerState::new(ListModel::new(rows.len(), 0, 0.), cx));
    ElasticList::new(&list, rows.map(|(title, detail)| (title.into(), detail.into())).to_vec())
}
```

`List::animated_layout(true)` springs the rows of the iOS-style `List` to their new places when one is inserted,
removed or reordered; rows are known by their ids.

```rust demo=list_layout
fn demo_list_layout(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::*};
    let people = window.use_keyed_state("people", cx, |_, _| vec!["Ada", "Grace", "Alan", "Edsger", "Barbara"]);
    let rotate = people.clone();
    let shown = people.read(cx).clone();
    div().flex().flex_col().gap_2().w(px(280.))
        .child(Button::new("rotate").child("Move the last to the top").on_click(move |_, _, cx| {
            rotate.update(cx, |people, cx| { people.rotate_right(1); cx.notify(); })
        }))
        .child(List::new("people").animated_layout(true).section(ListSection::new("all").rows(
            shown.into_iter().map(|name| {
                let people = people.clone();
                ListRow::new(name).title(name).on_click(move |_, _, cx| {
                    people.update(cx, |people, cx| { people.retain(|p| *p != name); cx.notify(); })
                })
            }),
        )))
}
```

## Long lists

`ElasticVirtualList` builds only the visible rows. `VirtualMetrics::derive(base, view_height, rows)` sizes it; its
state is a `ContainerState` over `ScrollModel::new(metrics.scroll, 0.)`, the same scroll physics as `ElasticScroll`.

```rust demo=virtual_list
fn demo_virtual_list(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::containers::{kit::{Base, ContainerState}, scroll::ScrollModel}};
    use parallax::widgets::containers::virtual_list::{ElasticVirtualList, VirtualMetrics};
    let metrics = VirtualMetrics::derive(Base::DEFAULT, 200., 500);
    let inbox = window.use_keyed_state("inbox", cx, |_, cx| ContainerState::new(ScrollModel::new(metrics.scroll, 0.), cx));
    ElasticVirtualList::new(&inbox, metrics, |row, _| {
        div().h_full().px_3().flex().items_center().child(format!("Message {}", row + 1)).into_any_element()
    })
}
```

| Container | Does |
|---|---|
| `scroll::ElasticScroll` | children in a viewport, with overscroll and fling |
| `refresh::ElasticRefresh` | pull to refresh over its children |
| `swipe::ElasticSwipe` | a row with swipe actions |
| `expander::ElasticExpander` | a header that opens and closes its content |
| `carousel::ElasticCarousel` | pages that follow the finger and snap |

Every container takes `.tuning(..)` for one instance (card, avatar, list and expander `.metrics(..)` too) and reads
`theme.parts.containers.*` otherwise ([hackable widgets](widgets-hackable.md)).

## Cards and avatars

```rust demo=card_avatar
fn demo_card_avatar(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use parallax::{prelude::*, widgets::containers::{kit::ContainerState, avatar::{AvatarModel, ElasticAvatar}}};
    use parallax::widgets::containers::card::{CardModel, ElasticCard};
    let card = window.use_keyed_state("trip", cx, |_, cx| ContainerState::new(CardModel::new(0.), cx));
    let avatar = window.use_keyed_state("ada", cx, |_, cx| ContainerState::new(AvatarModel::new(0.), cx));
    div().flex().items_center().gap_4()
        .child(ElasticCard::new(&card).width(240.).pressable(true).child("Lisbon").child("Three days by the sea"))
        .child(ElasticAvatar::new(&avatar, "Ada Lovelace"))
}
```

`ElasticCard` holds any children and sinks a little when `.pressable(true)` and pressed. `ElasticAvatar` shows the
initials of its name, or a picture from `.src(..)` that fades in over them.

## Zoom

`ZoomView` zooms and pans its child: pinch, double tap (2× about the tap, again to go back), Ctrl or Cmd + wheel, a
trackpad pinch. Zoomed in, a finger, the mouse or the wheel pans it, with inertia and a rubber band at the limits.
`on_change` hears the scale.

```rust demo=zoom
fn demo_zoom(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use std::sync::Arc;
    use parallax::{gpui::{Image, ImageFormat, ObjectFit, img}, prelude::*, widgets::ZoomView};
    let bytes = include_bytes!("../../../site/web/og.png");
    let photo = window.use_keyed_state("photo", cx, |_, _| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())));
    let scale = window.use_keyed_state("scale", cx, |_, _| 1f32);
    let shown = format!("{:.0}%", *scale.read(cx) * 100.);
    div().flex().flex_col().gap_2().w(px(360.))
        .child(div().h(px(190.)).rounded_lg().overflow_hidden().child(
            ZoomView::new("photo", img(photo.read(cx).clone()).size_full().object_fit(ObjectFit::Cover))
                .on_change(window.listener_for(&scale, |scale, now: &f32, _, cx| { *scale = *now; cx.notify() }))))
        .child(shown)
}
```

At 1× it leaves drags and the wheel to what holds it, so a feed of zoomable photos still scrolls.

```rust demo=zoom_in_scroll
fn demo_zoom_in_scroll(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use std::sync::Arc;
    use parallax::{gpui::{Image, ImageFormat, ObjectFit, img}, prelude::*, widgets::{ScrollView, ZoomView}};
    let bytes = include_bytes!("../../../site/web/og.png");
    let photo = window.use_keyed_state("photo", cx, |_, _| Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())));
    let photo = photo.read(cx).clone();
    div().w(px(360.)).h(px(320.)).child(ScrollView::new("feed").child(
        div().flex().flex_col().gap_3().children((0..4usize).map(|n| {
            div().flex_none().h(px(180.)).rounded_lg().overflow_hidden()
                .child(ZoomView::new(("post", n), img(photo.clone()).size_full().object_fit(ObjectFit::Cover)))
        }))))
}
```

Reference: [lists](../docs/widgets-lists.md), [card and avatar](../docs/widgets-card-avatar.md), [zoom](../docs/widgets-zoom.md).

Next: [Navigation](widgets-navigation.md). Up: [Widgets](widgets.md).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
