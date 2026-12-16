# Porting: Flutter is the second source of truth

Up: [AGENTS.md](../../AGENTS.md) · See also: [how to port from Flutter](../flutter.md), [credits](../credits.md), [upstream and patches](patches.md), [code style](code-style.md)

Flutter has spent a decade fixing touch, text input, IME and accessibility bugs on every platform. Parallax
does not reinvent that. It ports Flutter's work, credits it, and keeps tracking it.

| Flutter asset | How Parallax uses it |
|---|---|
| Android embedding, self-contained files (Java): `InputConnectionAdaptor`, `ListenableEditingState`, `TextEditingDelta`, `FlutterTextUtils`, `AndroidTouchProcessor`, `MotionEventTracker`, `KeyboardManager` (plus the input parts of `TextInputPlugin`) | **Ported as Java**, near-verbatim, in `crates/android/java/`. `MethodChannel` calls become JNI calls into Rust. |
| Android embedding, engine-bound files: `FlutterActivity`, `FlutterView`, `FlutterSurfaceView` | **Reference only.** Parallax writes its own small Activity and View, reading Flutter's for lifecycle, surface and inset handling. |
| iOS text input (`FlutterTextInputPlugin.mm` and its tests) | **Test oracle.** Its test cases become table-driven tests against upstream `gpui_platform_ios`; failures get Flutter's fix as a patch to our fork. |
| Web text editing (`text_editing.dart`: per-browser strategies) | Test oracle for upstream `gpui_platform_web`; fixes as patches or in `parallax-web`. |
| Framework algorithms (`velocity_tracker.dart`, `lsq_solver.dart`, `scroll_physics.dart`, `scroll_simulation.dart`, `friction_simulation.dart`, `scale.dart`, `overscroll_indicator.dart`, `constants.dart`) | Tests first run against upstream `gestures.rs` / `ScrollPhysics` / `SpringConfig`; where upstream fails or lacks the feature, Flutter's code is ported into the fork. Upstream's spring passed Flutter's cases, so it stays. |
| Platform behaviour (`TargetPlatform` defaults, selection handles, magnifier, text toolbar, haptics, touch-target minimums) | Ported as behaviour plus one target → behaviour table. No Material or Cupertino widgets: `parallax-widgets` has no fixed look, and the OS style presets draw each OS's look as theme data over them (owner decision, 2026-11-27). |
| Accessibility (`AccessibilityBridge.java`, `SemanticsObject.mm`) | Oracle only. Adapters come from AccessKit (`accesskit_android`, others). |

Rules for ported code:

1. **Upstream GPUI first, Flutter second.** Never build a parallel system next to upstream's. Flutter fixes go in as patches to our fork (filing upstream is paused, patch rule 14).
2. **Port, don't paraphrase.** Java stays Java with Flutter's structure, names and comments, so later Flutter fixes can be diffed in. Code translated to Rust keeps Flutter's names, constants and comments (see rule 9).
3. **Header on every ported file:** `Ported from flutter/flutter <path> @ <commit>. Copyright 2014 The Flutter Authors. BSD-3-Clause, see third_party/flutter/LICENSE.`
4. **Ledger:** add a row to `third_party/flutter/PORTED.md` for every ported file or test table.
5. **Licenses:** a crate with ported code declares `license = "Apache-2.0 AND BSD-3-Clause"` and ships `LICENSE-FLUTTER`
   (fork crates: a row of the `ported` table in `scripts/fork-crates.sh`). Keep `NOTICE` current.
6. **Ported tests are the spec.** A Flutter test case that encodes a bug fix becomes a named row in a Parallax test table, with the Flutter test name in the row.
7. **Naming:** "ports code from Flutter" is fine. Never use "Flutter" or Google marks in a crate or product name.
8. **Pinned Flutter stable tag:** recorded in `third_party/flutter/PORTED.md`. Track stable release tags, never master. When a new stable tag ships, diff every ledger row and port the fixes.
9. **Caveman Code applies to Rust translations.** Flutter's state becomes explicit enums and its rules become tables, with behaviour identical (its ported tests prove it). Ported Java is exempt; don't restyle it.
10. **Ledger records what was dropped.** A ported file that leaves parts of Flutter's original out (engine, plugin or channel code) lists them in its ledger row.
11. **Other permissive sources** (MIT, BSD, Apache-2.0, ISC, Zlib: React Native, gpui-component, winit and the like) are
    ported the same way: a header naming the source file and commit, a `NOTICE` credit, the licence file, and the term in
    the crate's licence expression. Never skip a port to avoid another credit. Copyleft code (GPL, LGPL, MPL) is reference
    only (owner decision, 2026-11-27).

---
*Last updated: 2026-12-12 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
