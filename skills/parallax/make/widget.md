# Make a widget

Up: [SKILL.md](../SKILL.md) · See also: [shaders](shader.md), [restyle ours](restyle.md), [motion recipes](../style/css-to-parallax.md), [layout and text](../app/layout.md), [the full guide page](../../../guide/make-a-widget.md)

**What it is:** a `#[derive(IntoElement)]` struct holding its data and a callback, with `impl RenderOnce`. The app
keeps the value; the widget shows it and reports changes.

| Step | Put here | Never here |
|---|---|---|
| 1. State | one `enum` per lifecycle, in the app's view, or `window.use_keyed_state(id, cx, init)` for what only the widget cares about | two `bool`s for one thing; state changed while rendering |
| 2. Shape | `div()` with flex, sizes from the theme | pixel positions copied from a mock-up |
| 3. Motion | style changes: `.transition(Props::.., Spring::..)` (`parallax-style`), last in the chain. One number: `window.animated(key, target, transition, cx)`. A finger: `Motion<T>` with `track` and `release` | a timer loop; an animation's end deciding what happens |
| 4. Theme | `cx.theme().colors`, `.radius`, `.size`; `Space::Group.px(window, cx)`; `Text::body(..)` | a hex colour or font size in the widget |
| 5. Surface | `.bg(..)`; glass `.backdrop(BackdropMaterial::glass())`; your WGSL `.backdrop(CustomMaterial::new(id, fallback))` | a shader without a fallback colour |
| 6. Input | `.on_click` (mouse, tap, Enter, Space). A hold or drag: `.on_mouse_down`, `_up`, `_up_out` **and** `.on_touch` (a tap reaches the mouse handlers only once the finger leaves) | hover as the only way in |
| 7. Access | `.role(..)`, `.aria_label(..)`, state (`.aria_toggled`, `.aria_selected`), `.tab_index(0)`, `.focus_visible(..)` | an icon button without a label |

```rust
use std::rc::Rc;
use parallax::{gpui::{Role, Toggled}, icons::icon, motion::*, prelude::*, widgets::space::Space};
use parallax_style::transition::{Props, TransitionExt};

/// One to five stars. The app keeps the value; this shows it and reports a new one.
#[derive(IntoElement)]
pub struct Rating { id: ElementId, value: usize, on_change: Rc<dyn Fn(usize, &mut Window, &mut App)> }

impl RenderOnce for Rating {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme().clone();
        div().id(self.id).role(Role::RadioGroup).aria_label("Rating").flex().gap(Space::Tight.px(window, cx))
            .children((1..=5_usize).map(|star| {
                let (on, change) = (star <= self.value, self.on_change.clone());
                div().id(star).flex().items_center().justify_center()
                    .size(theme.size.min_touch_target).rounded(theme.radius.full)          // theme, not numbers
                    .text_color(if on { theme.colors.primary } else { theme.colors.muted_foreground })
                    .child(icon("star"))
                    .role(Role::RadioButton).aria_label(format!("{star} stars"))           // screen readers
                    .aria_toggled(if star == self.value { Toggled::True } else { Toggled::False })
                    .tab_index(0).focus_visible(|s| s.bg(theme.colors.muted))              // keyboard
                    .on_click(move |_, window, cx| change(star, window, cx))               // mouse, touch, Enter, Space
                    .scale(if on { 1. } else { 0.85 })                                     // where it should be…
                    .transition(Props::COLORS | Props::TRANSFORM, Spring::SNAPPY)          // …and how it gets there
            }))
    }
}
```

Used in a view, which stores the answer:

```rust
let this = cx.entity();
Rating { id: "stars".into(), value: self.stars, on_change: Rc::new(move |stars, _, cx|
    this.update(cx, |this, cx| { this.stars = stars; cx.notify() })) }
```

It needs `parallax-style = "0.10"` for `.transition(..)`.

A complete one with its own state, a timer, a shader, touch, keys and a screen-reader action: the hold-to-delete button
in [make-a-widget](../../../guide/make-a-widget.md). Read it before writing a widget that a finger holds or drags.

**Done when:** it works with a mouse, a finger, the keyboard and a screen reader; in light and dark; with reduce motion
on; with a long label; and it draws no frames at rest.
