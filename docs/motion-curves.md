# Motion curves and tweens

`parallax-motion`'s [`curves`](../crates/motion/src/curves.rs) module is Flutter 3.50.1's `curves.dart`, `tween.dart`
and `tween_sequence.dart`, ported near-verbatim (ledger: [PORTED.md](../third_party/flutter/PORTED.md)).

## Curves

- **`Curve`**: `transform_internal(t)` is the curve; `transform(t)` adds Flutter's rules: 0.0 and 1.0 come back
  exactly, `t` outside `[0, 1]` trips a debug assertion. `flipped()` is Flutter's `Curve.flipped`.
- **Every Flutter curve** is a constant on `Curves`, named in SCREAMING_SNAKE_CASE (`Curves::EASE_IN_OUT`,
  `Curves::FAST_OUT_SLOW_IN`, `Curves::ELASTIC_OUT`, …). The curve kinds are small `Copy` structs with public fields:
  `Cubic`, `ThreePointCubic`, `Interval`, `Split`, `Threshold`, `SawTooth`, `FlippedCurve`, `Bounce(Direction)`,
  `Elastic { direction, period }`, `Linear`, `Decelerate`. Flutter's three elastic classes and three bounce
  singletons are one type each with a `Direction` (`In`, `Out`, `InOut`).
- **Any function is a curve**: `impl<F: Fn(f32) -> f32> Curve for F`, called as given (no endpoint rule), so GPUI's
  own easing functions (`gpui::ease_in_out`, `gpui::bounce(…)`) need no copies here. A shared curve (`Rc<C>`, also
  `Rc<dyn Curve>`) is the curve it shares, so `Interval { curve: rc, .. }` and `FlippedCurve(rc)` take one as is.
- **Into GPUI**: `Animation::new(d).with_easing(Curves::EASE.easing())`.
- **`CatmullRomSpline` / `CatmullRomCurve`** (`Curve2D`) compute in `f64` like Flutter. Flutter's sampler draws
  subdivision points from Dart's seeded `Random`; that generator is ported too ([third_party/dart](../third_party/dart/PORTED.md)),
  so the samples, and the curve's values, are Flutter's own. Both are always precomputed, so bad control points are a
  `parallax::motion::Error` from `new`, where Flutter asserts (lazily, unless built with `.precompute`).

Parametric values are `f32`, as GPUI's easing takes. Flutter's `Cubic` throws on NaN; here NaN comes back (library
code never panics).

## Lerp and tweens

- **`Lerp`** (`fn lerp(a, b, t) -> Self`) is Flutter's `lerp` statics for GPUI's types: `f32` (`lerpDouble`: equal ends
  stay, `t = 1` lands exactly on `b`), `i32` (rounds, `IntTween`), `Pixels`, `Rems`, `Point`, `Size`, `Bounds`
  (`Rect.lerp`), `Edges`, `Corners`, `AbsoluteLength` / `DefiniteLength` (different units jump at `t = 0.5`), `Rgba`
  and `Hsla` (`Color.lerp`: per RGB channel, clamped). GPUI's own `Interpolate` (springs) turns `Hsla` around the hue
  circle and does not land exactly on `b`; `Lerp` keeps Flutter's results. `BackdropMaterial` lerps every field
  (one row per field in `MATERIAL_FIELDS`), so `Tween<BackdropMaterial>` driven by a `Motion<f32>` progress makes
  glass arrive or change. Implement `Lerp` to tween your own type.
- **`Animatable<T>`**: `evaluate(t)` is Flutter's `transform` / `evaluate`. Named so it never clashes with
  `Curve::transform`: every curve is an `Animatable<f32>` with Flutter's `CurveTween` rule, so there is no
  `CurveTween` type, and `Tween::new(0.0, 100.0).chain(Curves::EASE)` reads as Flutter's
  `tween.chain(CurveTween(curve: Curves.ease))`.
- **Tweens**: `Tween<T: Lerp>` (also Flutter's `ColorTween`, `SizeTween`, `RectTween`, `IntTween`; `ColorTween` is a
  `Tween<Hsla>` alias), `ReverseTween`, `StepTween`, `ConstantTween`, `FromCallback` (`Animatable.fromCallback`),
  `TweenSequence` of `TweenSequenceItem { tween, weight }`, `FlippedTweenSequence`. A type that cannot lerp is a
  compile error, where Flutter throws at run time. Nullable tweens (fading from no colour) are not ported.

## Tests

[`curves/tests.rs`](../crates/motion/src/curves/tests.rs): one table row per expectation of Flutter's
`curves_test.dart`, `tween_test.dart` and `animations_test.dart`'s `TweenSequence` cases, named after the Flutter
test; plus endpoint, bounds and continuity rows over every predefined curve, Dart `Random` values printed by the Dart
VM, and GPUI type lerps. Not ported: `toString` checks, `Matrix4Tween` / `BorderTween` / `BorderRadiusTween` (no such
GPUI types), and the controller-driven cases (`parallax-motion`'s tables). Run: `cargo test -p parallax-motion curves`.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
