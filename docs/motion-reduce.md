# Reduce motion

Part of [motion values](motion-values.md).

`ReduceMotion` (`System` default, `Always`, `Never`) resolves against `App::reduce_motion`; what reduced does is one
table, `MotionKind::reduced` ([reduce.rs](../crates/motion/src/motion/reduce.rs)): each kind of animation → a
`Reduced` reaction. `ReduceMotion::reaction(kind, os)` reads it (`None`: run as is). `Motion` and
`AnimationController` both carry a `kind` (`with_kind`) and implement both reactions; a controller decides on a run's
first tick, the first time it sees the OS setting. A row changes in `MotionKind::reduced` and this table together.

Three layers decide, each over the one before: the OS (`App::reduce_motion`), the app's setting
(`AppReduceMotion`, a GPUI global; unset, the OS decides) and each motion's own `ReduceMotion`. Every motion in
parallax-motion (`window.animated`, chains, presence, layout transitions, `AnimatedSize`, navigators) and
parallax-style's transitions pass `AppReduceMotion::resolve(cx)` where they would pass the OS's value, so a motion
left at `System` follows the app. The widgets theme sets the global in `Theme::set` from `theme.motion.reduce_motion`,
as it sets the icon theme: motion cannot read the theme (it sits below widgets), so the theme hands its setting down.

| `MotionKind` | `Reduced` | What happens | Source |
|---|---|---|---|
| `Motion`, `Implicit`, `LayoutTransition`, `AnimatedSize` | `Jump` | to the target on the next frame; a decay clamps into its bounds; a simulation or app driver stops where `Driver::reduced` says | Reanimated |
| `Chain`, `Presence` | `Jump` | the chain's controller lands where it heads (end, `target`, a repeat's upper end), `on_complete` fires | Reanimated |
| `Controller`, `Route` | `Faster` | timed runs at 5% of the duration, flings × 200 velocity, `repeat`/`animate_with` unchanged | Flutter `AnimationBehavior.normal` |
| `Hero` ([motion-hero.md](motion-hero.md)) | `Jump` | no flight: heroes show in their pages | Parallax (Flutter flies at 5% speed) |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
