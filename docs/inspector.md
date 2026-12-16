# Layout inspector

A debug overlay on any window whose view is wrapped in [`Root`](../crates/widgets/src/root.rs), from
[inspector.rs](../crates/widgets/src/inspector.rs). It shows, live, why a layout looks the way it does: padding,
gaps, baselines, and the boxes that break a rule.

## Use it

| Target | Toggle |
|---|---|
| macOS, iOS with a keyboard | Cmd+Shift+I |
| Windows, Linux, Android with a keyboard | Ctrl+Shift+I |
| Web | Alt+Shift+I (the browser keeps Ctrl/Cmd+Shift+I for its DevTools; owner decision, 2026-12-08) |

The key is one `TOGGLE_KEY` constant; `parallax::widgets::inspector::toggle(window, cx)` opens it from code (a
button on a phone with no keyboard). Try it on any page of `cargo parallax run` in [examples/widgets](../examples/widgets).

- **Hover**: the element under the pointer is picked; the app gets no pointer events. Scroll to pick a deeper
  element under the same point. **Click** pins it and the app is live again; "Pick another" goes back to hover.
- The side panel (GPUI reserves 30 rem on the right while it is open) lists the picked element's source line,
  bounds, content size, padding, gap, font size and line height, and its flags.
- **Edit styles**: a pinned element's style, live, copied as code: [inspector-style-edit.md](inspector-style-edit.md).

## What is painted

| Mark | Where | Colour (from [`InspectorTokens`](../crates/widgets/src/inspector.rs)) |
|---|---|---|
| Outline | the picked element | Flutter `debugPaintSize` cyan; flag red when flagged |
| Padding | the picked element and every `VStack` / `HStack` / `Cluster` / `Section` | green at Flutter's 0x90 alpha |
| Gaps | between a stack's neighbouring children | purple at Flutter's 0x90 alpha |
| Baselines | each line of a picked element that sets its own text | Flutter's alphabetic baseline green |
| Rulers | window top and left, numbered in device px from the picked element's origin | the harness's blueprint inks |
| Flags | labels under the picked element, and on overflowing stack children | Flutter's overflow label red on white |

Flags (`findings`, decided in a pure function):

- **Tap target** smaller than the theme's `size.min_touch_target` (the [behaviour table](behaviour.md)'s row: 48, 44,
  36 on macOS) on an element with a pointing-hand cursor. Flutter's `MinimumTapTargetGuideline`.
- **Contrast** below 4.5:1 (3:1 for text of 18 px, or bold 14 px), the element's text colour blended over its own
  background, else the theme's. Flutter's `MinimumTextContrastGuideline`, measured with
  [`surface::contrast`](../crates/widgets/src/surface.rs).
- **Overflow**: content larger than the picked box, or a stack child past its stack's edges (the flex culprit).
- **Off grid**: an edge off the device-pixel grid (the harness's check, `blueprint::off_grid_edge`).

## How it works

GPUI already has an inspector (debug builds or its `inspector` feature): `Window::toggle_inspector`, hover picking
over every element's hitbox, and a renderer hook (`App::set_inspector_renderer`) that gets the picked `Div`'s
`DivInspectorState` (bounds, content size, style). [`init`](../crates/widgets/src/lib.rs) registers the panel and the
picked-element view there; `InspectorMode { Off, Hover, Pinned(id) }` names GPUI's pick state. No fork patch.

Stacks ([stack.rs](../crates/widgets/src/layout/stack.rs)) report themselves while the inspector is open: an absolute
probe child as big as the stack gives its own box, `on_children_prepainted` its children's. The panel takes the
frame's reports when it renders. The probe counts toward a scrolling stack's content size while open.

Which windows are open lives in one GPUI global (`Inspection`), kept in step with GPUI, the source of truth: GPUI
calls the panel only while its inspector is open, so the panel opens an entry GPUI opened another way, and a
`Watch` (one `state × event` table) closes one whose panel stopped running a frame after a stack reported. A
closed window's entry goes with it (`App::on_window_closed`).

The painters (rulers, hairlines, labels, outlines, the pixel-grid check) live in
[blueprint.rs](../crates/widgets/src/blueprint.rs), shared with the [widget harness](../crates/widget-harness).

## Cost

All of it is behind `cfg(any(debug_assertions, feature = "inspector"))`, the same gate as GPUI's inspector: a release
build has no key binding, no probe and no panel. The `inspector` cargo feature (on `parallax` and `parallax-widgets`)
keeps it in a release build. A feature is fine here: it adds a debug tool, it changes no app behaviour (AGENTS.md's
rule is about behaviour).

Not covered: window-wide tap-target and contrast scans (GPUI keeps the painted scene and the accessibility tree
private outside test builds), views GPUI caches (their stacks do not prepaint again), and the harness loupe (it needs
the harness's offscreen pixels).

Sources: Flutter `rendering/debug.dart`, `box.dart`, `debug_overflow_indicator.dart`,
`flutter_test/accessibility.dart` @ 3.50.1 ([ledger](../third_party/flutter/PORTED.md)); GPUI's `inspector.rs`.

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
