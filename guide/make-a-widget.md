# Make your own widget

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** a widget is a small piece of state and a function that draws it. Parallax hands you the hard parts
(springs, theme, touch, shaders, screen readers), so you write only what makes your control yours, and it sits beside
ours as an equal.

## The story

Sooner or later your app needs a control nobody ships. Say, a delete button you have to *hold*, so a stray tap never
costs anyone their photos. Most toolkits leave you two bad choices: bend their button until it breaks, or paint your
own from nothing and learn months later that it ignores fingers, keyboards and blind people.

Parallax's widgets are not special. They are made from parts, and you get the same parts. So the question is never
"does Parallax have this widget?" but "which parts does it need?". The people using your app get a control that fits
the job, moves under their finger, follows their dark mode and text size, and can be read aloud, on every platform.

## Before you build: four questions

1. **Does one of ours fit?** Use it ([Widgets](widgets.md)).
2. **Is only the look wrong?** Restyle it: every number is a field ([Restyle ours](widgets-hackable.md)).
3. **Is it your product's own idea?** Build it. That is this page.
4. **Must it be the operating system's own?** A map, a web page, Apple Pay: use an [inlay](inlays.md).

## The recipe

| Step | Ask | It goes in |
|---|---|---|
| 1. State | What can it be doing right now? | one `enum`, in your view or in `window.use_keyed_state` |
| 2. Shape | What is it made of? | `div()` and friends: a `#[derive(IntoElement)]` struct with a `render` |
| 3. Motion | How does it get from one state to the next? | `window.animated(..)` for a value, `.transition(..)` for a style ([Motion](motion.md)) |
| 4. Theme | Which colours and sizes? | `cx.theme()` and `Space`, never a number of your own ([Theming](theming.md)) |
| 5. Surface | Is plain colour enough? | `.bg(..)`, glass, or your own WGSL with `.backdrop(..)` ([Glass](glass.md)) |
| 6. Input | Who can use it? | mouse, `.on_touch`, keys, and a role and a label ([Accessibility](accessibility.md)) |

One rule holds it together: **motion shows the state, it never decides it.** The button below is confirmed by a
timer, not by its animation reaching the end, so it still works for someone who turned animations off.

## A whole one

Hold it. Let go early and it drains back. `.transition` comes from `parallax-style`, a dependency of its own.

```rust demo=hold_button
fn demo_hold_button(window: &mut Window, cx: &mut App) -> impl IntoElement {
    use std::{rc::Rc, time::Duration};
    use parallax::{gpui::{CustomMaterial, KeyDownEvent, MouseButton, Role, ShaderId, TouchPhase, relative}, motion::*, prelude::*, widgets::{Text, space::Space}};
    use parallax_style::transition::{Props, TransitionExt};

    const HOLD: Duration = Duration::from_millis(900);
    // params[0] is the colour, params[1].x how far it has filled: it brightens towards that edge.
    const GLOW: &str = "// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let glow = exp(-abs(i.local.x - i.size.x * i.params[1].x) / 18.0) * 0.6;
    return vec4<f32>(mix(i.params[0].rgb, vec3<f32>(1.0), glow), i.params[0].a);
}";

    // 1. State: one enum. Dropping the task cancels the hold.
    enum Hold { Idle, Holding { _confirm: Task<()> } }
    struct HoldState { hold: Hold, glow: Option<ShaderId> }

    // 2. The widget: its data, and what it reports.
    type Confirm = Rc<dyn Fn(&mut Window, &mut App)>;
    #[derive(IntoElement)]
    struct HoldButton { id: ElementId, label: SharedString, on_confirm: Confirm }

    impl HoldState {
        fn press(&mut self, confirm: Confirm, window: &mut Window, cx: &mut Context<Self>) {
            if let Hold::Holding { .. } = self.hold { return }
            let task = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(HOLD).await;
                this.update_in(cx, |this, window, cx| { this.release(cx); confirm(window, cx) }).ok();
            });
            self.hold = Hold::Holding { _confirm: task };
            cx.notify();
        }
        fn release(&mut self, cx: &mut Context<Self>) { self.hold = Hold::Idle; cx.notify() }
    }

    impl RenderOnce for HoldButton {
        fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
            let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| HoldState {
                hold: Hold::Idle,
                glow: cx.register_material_shader(GLOW).ok(),
            });
            let (holding, glow) = { let s = state.read(cx); (matches!(s.hold, Hold::Holding { .. }), s.glow) };

            // 3. Motion: it shows the state and never decides it. The timer confirms, not the animation.
            let (target, transition): (f32, Transition) = match holding {
                true => (1., Timing::new(HOLD, Curves::LINEAR).into()),
                false => (0., Spring::SNAPPY.into()),
            };
            let filled = window.animated("fill", target, transition, cx).clamp(0., 1.);

            // 4. Theme: every colour and size is a token.
            let theme = cx.theme().clone();
            let (danger, radius) = (theme.colors.danger.opacity(0.45), theme.radius.full);
            let rgba = parallax::gpui::Rgba::from(danger);

            // 5. Surface: your shader, with a plain colour where it can't run. A full-size pill behind a growing window.
            let pill = div().h_full().w(relative(1. / filled.max(0.001))).rounded(radius);
            let pill = match glow {
                Some(id) => pill.backdrop(CustomMaterial::new(id, danger)
                    .param(0, [rgba.r, rgba.g, rgba.b, rgba.a]).param(1, [filled, 0., 0., 0.])),
                None => pill.bg(danger),
            };
            let fill = div().absolute().left_0().top_0().bottom_0().w(relative(filled)).overflow_hidden().child(pill);

            // 6. Input: mouse, finger, keys and screen readers all reach the same two calls.
            let press = { let (state, confirm) = (state.clone(), self.on_confirm.clone());
                Rc::new(move |window: &mut Window, cx: &mut App| state.update(cx, |s, cx| s.press(confirm.clone(), window, cx))) };
            let release = Rc::new(move |cx: &mut App| state.update(cx, |s, cx| s.release(cx)));
            let confirm = self.on_confirm;

            div().id(self.id).relative().overflow_hidden().flex().items_center().justify_center()
                .h(theme.size.min_touch_target).px(Space::Group.px(window, cx)).rounded(radius)
                .bg(theme.colors.muted).border_2().border_color(theme.colors.border)
                .child(fill)
                .child(div().relative().child(Text::body(self.label.clone())))
                .on_mouse_down(MouseButton::Left, { let press = press.clone(); move |_, window, cx| press(window, cx) })
                .on_mouse_up(MouseButton::Left, { let release = release.clone(); move |_, _, cx| release(cx) })
                .on_mouse_up_out(MouseButton::Left, { let release = release.clone(); move |_, _, cx| release(cx) })
                .on_touch({ let (press, release) = (press.clone(), release.clone()); move |touch, window, cx| match touch.phase {
                    TouchPhase::Started => press(window, cx),
                    TouchPhase::Moved => {}
                    TouchPhase::Ended | TouchPhase::Cancelled => release(cx),
                } })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") { press(window, cx); cx.stop_propagation() }
                })
                .on_key_up(move |_, _, cx| release(cx))
                .tab_index(0).focus_visible(|s| s.border_color(theme.colors.ring))
                .role(Role::Button).aria_label(self.label).aria_description("Hold to confirm")
                .on_a11y_action(parallax::gpui::accesskit::Action::Click, move |_, window, cx| confirm(window, cx))
                .scale(if holding { 0.97 } else { 1. })
                .transition(Props::TRANSFORM, Spring::SNAPPY)
        }
    }

    let deleted = window.use_keyed_state("deleted", cx, |_, _| 0);
    let label = match *deleted.read(cx) { 0 => "Hold to delete".into(), n => format!("Deleted {n}. Again?") };
    HoldButton {
        id: "delete".into(), label: label.into(),
        on_confirm: Rc::new(move |_, cx| deleted.update(cx, |n, cx| { *n += 1; cx.notify() })),
    }
}
```

## Why each part is where it is

- **State is an enum, not two flags.** "Holding, but with no timer" can't be written down, so it can't happen.
  Dropping the timer cancels it: letting go is one line.
- **The widget keeps its own state by id** (`use_keyed_state`) and reports with a closure. What it *means*, a deleted
  photo, stays in your app.
- **`.on_touch` as well as the mouse.** A tap reaches you as a click once the finger has left. A hold has to know
  when the finger lands.
- **The shader has a plain colour behind it.** Where the graphics can't run it, the fallback colour draws.
- **`Click` for a screen reader confirms at once.** Its user has already chosen the button on purpose.

## Make it yours to tune

Once it works, give its numbers names: a struct with a `Default` (`hold`, `glow`, `press_scale`) and a `.metrics(..)`
setter. That is all "hackable" means, and it is how ours are built ([Restyle ours](widgets-hackable.md)).

| If | Then |
|---|---|
| a finger drags it | keep a `Motion<T>`: `track` while the finger is down, `release` with its speed ([values](../docs/motion-values.md)) |
| it opens over the page | build it on `Root`'s popover or dialog ([Overlays](widgets-overlays.md)) |
| it needs its own drawing | GPUI's `canvas(..)`, or a whole scene with [3D](3d.md) |
| many rows hold it | give every one its own id; state follows the id |

Next: [Widgets](widgets.md), [Restyle ours](widgets-hackable.md). Or the other road: [Inlays](inlays.md).

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
