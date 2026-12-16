# From the web: CSS, Tailwind and Framer Motion

Up: [SKILL.md](../SKILL.md) · See also: [press, hover, toggle](recipes-state.md), [enter and exit](recipes-enter-exit.md), [scroll](recipes-scroll.md), [layout and shared elements](recipes-layout.md), [loops, numbers, keyframes](recipes-loops.md), [motion guide](../../../guide/motion.md)

GPUI's `Styled` builder is Tailwind's vocabulary (`.flex().gap_4().p_4().rounded_lg().shadow_md()`), and the
`parallax-style` plugin (own dependency, `parallax-style = "0.10"`) adds the motion half: write end states and they
animate. Imports: `use parallax_style::{aliases::*, choreo::*, layout_id::LayoutIdExt, scroll::*,
transition::{Props, TransitionExt}, variants::VariantsExt};`, plus `parallax::gpui::StyledTransform` (`.scale`,
`.translate_y`, …), `parallax::motion::{Spring, Timing}` and `parallax::motion::chain::{Effects, Presence}`. Docs: [plugin-style.md](../../../docs/plugin-style.md),
[plugin-style-motion.md](../../../docs/plugin-style-motion.md).

| Web | Parallax |
|---|---|
| `flex flex-col items-center justify-between gap-4 flex-1 min-w-0 flex-wrap` | `.flex().flex_col().items_center().justify_between().gap_4()`, `.flex_1().min_w_0()`, `.flex_wrap()` |
| `grid grid-cols-3 col-span-2` | `.grid().grid_cols(3)`, child `.col_span(2)`; responsive cards: `AutoGrid::min_col(..)` |
| `p-4 px-4 mt-2 mx-auto w-full h-8 size-6 max-w-[640px] w-[2rem]` | `.p_4().px_4().mt_2().mx_auto().w_full().h_8().size_6().max_w(px(640.)).w(rems(2.))` |
| `relative absolute inset-0 top-0 overflow-hidden overflow-y-scroll` | `.relative().absolute().inset_0().top_0().overflow_hidden()`; scroll: `.id(..).overflow_y_scroll().track_scroll(&handle)` |
| `bg-* text-* border border-* opacity-60 rounded-xl shadow-lg` | `.bg(c).text_color(c).border_1().border_color(c).opacity(0.6).rounded_xl().shadow_lg()` (colours from the theme) |
| `text-sm font-semibold truncate text-center whitespace-nowrap cursor-pointer` | `.text_sm().font_weight(FontWeight::SEMIBOLD).truncate().text_center().whitespace_nowrap().cursor_pointer()` |
| `transition-colors duration-150 ease-in-out` / `transition-all` | `.id(..)` … `.transition(Props::COLORS, Timing::new(DURATION_150, EASE_IN_OUT))` / `.transition_all(Spring::SNAPPY)` (last in the chain) |
| `scale-95`, `-translate-y-1` (animated) | before `.transition(..)` (its result is not `Styled`): `.scale(0.95)`, `.translate_y(px(-4.))` |
| `@starting-style` / Framer `initial` | `.starting_style(\|s\| s.opacity(0.).scale(0.95))` |
| `ease-in` `ease-out` `ease-in-out`, `duration-75…1000`, `delay-*` | `EASE_IN`, `EASE_OUT`, `EASE_IN_OUT`, `DURATION_75` … `DURATION_1000` (the same values as delays) |
| tailwindcss-animate `animate-in fade-in zoom-in-95 slide-in-from-top-2` | `.animate(id).animate_in(REST.fade(0).zoom(95).top(Shift::Spacing(2.)))`; `animate-out …-to-*`: `.animate_out(..)` |
| `animate-spin` `animate-ping` `animate-pulse` `animate-bounce` | `svg().animate_spin(id)`; `.animate(id).animate_loop(&PING)` / `&PULSE` / `&BOUNCE` |
| `@keyframes` / Framer `x: [0, 100, 50]` | `.animate(id).scale_keyframes(keyframes([(0., 1.), (0.4, 1.3), (1., 1.)]))` (`fade_`, `move_`, `tint_keyframes`) |
| Framer `variants` + `staggerChildren` | `rows.animate_list(id, Duration::ZERO).fade_in().stagger_children(stagger(ms(40)))` |
| Framer `AnimatePresence` + `exit` | `Presence::new(id, div()).entering(..).exiting(..)` with `Effects` or presets (`FadeInRight`) |
| Framer `layoutId` / `layout`, `view-transition-name` | `.layout_id("pill")` on both elements / `.morph_layout("panel")`; siblings: `.animated_layout(scope, Spring::GENTLE)` |
| `useScroll` + `useTransform`, `animation-timeline: scroll()` / `view()` | `scroll_value(&handle, [0., 300.], [px(0.), px(-100.)])`; chain `.scroll_timeline(&handle, view(i, ViewRange::Entry))` |
| `useSpring` / `animate(value)` on a number | `window.animated(key, target, Spring::GENTLE, cx)` (any `f32`, `Pixels`, `Hsla`, …) |
| `hover:` `active:` `focus-visible:` `group-hover:` | `.hover(\|s\| ..)` `.active(..)` `.focus_visible(..)` `.group("g")` + `.group_hover("g", ..)` (instant; animate from state: `.on_hover`) |
| `dark:` `md:` `data-[state=open]:` | `.dark(cx, \|s\| ..)`, `.at(SizeClass::Medium, window, \|s\| ..)`, `.data(State::Open, &states, \|s\| ..)` |
| `motion-safe:` / `motion-reduce:` / `prefers-reduced-motion` | `.motion_safe(cx, ..)` / `.motion_reduce(cx, ..)`; chains, transitions and morphs already jump under reduce motion |

`.rotate(degrees(12.))`, `.skew_x(..)`, `.scale_xy(..)`, `.transform_origin(..)` work on every element; clicks follow the
transform, layout doesn't move. Limits: no blur or filter animation, no gradient transitions.
