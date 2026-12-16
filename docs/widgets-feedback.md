# Widget feedback: progress bar, level bar, spinner, skeleton, badge, banner

Ported from gpui-kit's progress, spinner, progress circle, skeleton and badge with Flutter's indicator maths
([ledgers](../third_party/gpui-kit/PORTED.md), [Flutter](../third_party/flutter/PORTED.md),
[flutter_animate](../third_party/flutter_animate/PORTED.md)). Toasts: [widgets-toast.md](widgets-toast.md). Theme rows:
`theme.feedback` ([theme_feedback.rs](../crates/widgets/src/theme_feedback.rs)): status colours, toast, progress,
spinner (its look), skeleton (its effect) and badge rows, and their default transitions.

```rust
ProgressBar::new("upload").accessibility_label("Upload").value(Some(40.)).buffer(Some(70.)).value_text("2 of 5 files")
ProgressBar::new("sync").accessibility_label("Syncing")                      // endless
Spinner::new("busy").accessibility_label("Loading").look(SpinnerLook::Spokes) // or the theme's look
SkeletonGroup::new("card").accessibility_label("Loading profile")
    .child(Skeleton::new("avatar").shape(SkeletonShape::Circle))
    .child(Skeleton::new("text").shape(SkeletonShape::Text { lines: 3 }))
Badge::new("inbox-badge", BadgeContent::Count(120), inbox_button).accessibility_label("120 unread")
```

| Widget | Behaviour | Screen readers |
|---|---|---|
| [`ProgressBar`](../crates/widgets/src/progress.rs) | A value in `range(min, max)` (0–100) filling from the start edge (the right in right to left), sliding to a new value; a buffer ahead of it; without a value, Flutter's two-line endless animation (1800 ms) | `ProgressIndicator` with value, min and max and `value_text`; busy and no value while endless |
| [`Spinner`](../crates/widgets/src/spinner.rs) | Three looks of one widget (`SpinnerLook`): Material's circular arc (Flutter's head, tail, offset and rotation tweens), iOS's eight spokes, or Material 3 Expressive's morphing shape ([widgets-loading.md](widgets-loading.md)); `.value(Some(f))` fills the ring, reveals spokes (Cupertino's `partiallyRevealed`) or morphs the shape; `.contained(true)` puts it on a round container | `ProgressIndicator`; busy while endless, else the value as a percentage |
| [`Skeleton`](../crates/widgets/src/skeleton.rs) | `Rect`, `Circle` or `Text { lines }` (the last line 60 %); pulses (gpui-kit) or shimmers (flutter_animate) | hidden; `SkeletonGroup` is a busy group with the app's label |
| [`Badge`](../crates/widgets/src/badge.rs) | A count (hidden at 0, "99+" above `max`), a dot or text on a corner of its child (`TopEnd` … `BottomStart`, start and end mirrored in right to left); fades in and out | folds into the child's description ("Inbox, button, 3 unread"); its shape is no node |
| [`LevelBar`](../crates/widgets/src/level_bar.rs) | GtkLevelBar: a value in `range` (0–1) as one fill or, `LevelMode::Discrete`, a square block per unit in a trough rounded at its ends (past 64 units, one fill); the offset topping the value picks the fill's colour (`DEFAULT_OFFSETS`: low 0.25 warning, high 0.75 accent, full 1.0 success, as fractions of the range) | `Meter` with value, min, max and `value_text` |
| [`Banner`](../crates/widgets/src/banner.rs) | AdwBanner: a title and an optional button (`button_label`, `button_variant`, `on_button`), hidden until `revealed`, sliding down in and up out ([reveal.rs](../crates/widgets/src/reveal.rs), measured height) | `Status`, polite live region named by the title; the button after it |

Endless animations (the endless bar's lines, a spinner's arc or spokes, a skeleton's pulse or shimmer) are GPUI paint
animations ([patch 0132](../patches/0132-paint-animations.patch), `looping` in
[animate.rs](../crates/widgets/src/animate.rs)): the window paints them again before each present, from the loop's
phase (Flutter's `repeat`, from when the element was first drawn), and renders, lays out and paints no view for it, as
a Flutter indicator repaints only its own layer. Its element lays the part out (part styles keep sizing it) and the
animation paints the part's background, border and shadow. Only a drawn one runs, so a removed or hidden one costs
nothing (the [no-idle-frames rule](motion-idle-check.md)); under reduced motion it paints a still frame (a centred
bar, three quarters of a ring, still spokes, a still skeleton) once. Value changes use `Motion`s; reduced, they jump.

## Parts, states, motion

| Widget | Parts | States it sets | Motion |
|---|---|---|---|
| `ProgressBar` | `Track`, `Buffer`, `Indicator`; `Styled` styles the bar | `Busy` (endless) | `ProgressMotion { value, period }` |
| `Spinner` | `Track` (a determinate ring), `Indicator`, `Container` (contained only, its background; its text colour is the contained shape's default); a painted part's colour is its text colour | `Busy` (endless) | `SpinnerMotion { value, spokes_period, circular_period }` |
| `Skeleton` | `Bone` (each shape or line), `Highlight` (the shimmer band) | `Busy` (always) | `SkeletonMotion { cycle }` (period and curve) |
| `Badge` | `Badge`, `Label`; `Styled` styles the box around the child | none | `BadgeMotion { show }` |
| `LevelBar` | `Trough`, `Fill` (or each filled block), `Empty` (each empty block) | none | `LevelBarMotion { value }` |
| `Banner` | `Strip`, `Title`, `Button` (forwarded to the button's `Surface`) | none | `BannerMotion { show, hide }` |

Defaults come from `theme.feedback` and `theme.motion`; contract: [widgets-styling.md](widgets-styling.md).

## Parity

| Feature | gpui-kit | Flutter | React Aria / Radix / RN | Parallax |
|---|---|---|---|---|
| Determinate and endless bar | yes | `LinearProgressIndicator` | `useProgressBar` / Progress | present |
| Range, value text | 0–100 | 0–1 | `minValue`, `maxValue`, `valueLabel` | present |
| Buffer | — | — (M2 had none) | MUI `buffer` | present |
| Circular and spokes looks | circle, icon spinner | Material, Cupertino | RN `ActivityIndicator` (platform look) | present (one widget, theme picks) |
| Determinate ring | `ProgressCircle` | `value` | — | present (`Spinner::value`) |
| M3 Expressive loading indicator, contained | — | — (Compose `LoadingIndicator`) | — | present (`SpinnerLook::Morph`, `contained`) |
| Track gap, stop indicator, stroke cap | — | M3 2024 | — | deferred: part styles cover colour and size |
| Skeleton pulse, shimmer, shapes | pulse | flutter_animate shimmer | RN skeleton libs | present |
| Badge count cap, dot, text, corner, RTL | yes, icon badge | `Badge`, `Badge.count` | MUI Badge | present; icon badge deferred (no icon set) |
| Badge read with its child | — | merged semantics | `aria-describedby` | present (child's description) |
| Level bar, offsets, discrete | — | — | GTK `GtkLevelBar` (docs only, LGPL) | present; offsets are fractions of the range |
| Banner | — | `MaterialBanner` | AdwBanner (docs only) | present |

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
