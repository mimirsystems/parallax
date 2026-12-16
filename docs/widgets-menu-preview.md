# Context menu preview (Haptic Touch)

[`menu/preview.rs`](../crates/widgets/src/menu/preview.rs), drawn by `ContextMenu` in
[`menu.rs`](../crates/widgets/src/menu.rs) on every target: a long press lifts the element, blurs and dims the window
behind it and shows the menu under the lifted preview. Ported from Flutter's `CupertinoContextMenu`
(`cupertino/context_menu.dart` @ 3.50.1, [ledger](../third_party/flutter/PORTED.md)). Menus in general:
[widgets-menu.md](widgets-menu.md).

```rust
ContextMenu::new("photo")
    .preview_on(PreviewOn::TouchAndMouse)            // default Touch; Never keeps the plain menu
    .preview(|window, cx| big_photo(window, cx))      // optional: drawn instead of the element, in its box
    .preview_tokens(|mut t| { t.lift = 1.1; t })      // optional: over theme.parts.menu_preview
    .child(photo)
    .items([MenuItem::new("Share"), MenuItem::new("Delete").danger()]);
```

## When it lifts

| Opener | `Touch` (default) | `TouchAndMouse` | `Never` |
|---|---|---|---|
| Touch long press | lifted preview | lifted preview | menu at the finger |
| Right click | menu at the pointer | lifted preview | menu at the pointer |
| Shift+F10, Menu key | menu at the corner | menu at the corner | menu at the corner |

The table is `PreviewOn::lifts`; add a row per new opener. Claiming the long press plays the platform's long-press
haptic (`GestureTuning::long_press_haptic`: heavy impact on iOS, as Flutter's menu).

## What it draws

- **The layer** (`preview_layer`): a full-window frosted backdrop (`BackdropMaterial::frosted(blur)`) under a dim. A
  window that draws no backdrops (the Solid material tier) shows only the dim. A press on it closes the menu.
- **The preview**: the element itself, moved into the layer (its place keeps its size), or the app's `.preview`
  (the element hides at opacity 0). It grows about its centre by the lift that keeps it inside the safe area
  (`lift_scale`, Flutter's `_getScaleFactor`, between `min_lift` and `lift`), rounds its corners and casts Flutter's
  shadow. It is a picture: nothing in it answers the pointer.
- **The menu** hangs under the lifted preview `gap` away, aligned by where the element sits (`menu_align`, Flutter's
  `_contextMenuLocation`), flipping above it when there is no room below (the widgets' `Positioner`). When it fits
  neither way the preview moves up so both fit (`preview_origin`, Flutter's clamp). Under a preview the menu takes
  the generic menu's metrics (`theme.parts.menu`: width, padding, concentric radius, row height), under the app's
  part styles.

## Tokens

`MenuPreviewTokens` (`theme.parts.menu_preview`, a menu's own with `.preview_tokens`): every default is a measured
Flutter value, named in its field's doc. `lift` 1.15, `min_lift` 1.02, `radius` 12, shadow black 0.25 / blur 10 /
spread 0.5, `blur` 5, `dim` `#04040F` at 40 %, `edge` and `gap` 20. `open` is a spring of Flutter's 335 ms whose
damping 0.61 matches `easeOutBack`'s 8.7 % overshoot; `close` is critically damped and 20 % faster (exits faster, no
bounce). One `Motion` (`MenuState::lift`) drives the scale (past 1 while it overshoots) and, clamped, the blur, dim,
radius and shadow. Reduce motion jumps it, as every menu motion. The menu stays drawn until both its reveal and the
lift are down.

## Not yet

Flutter's progressive grow during the press (GPUI reports a long press once, when it is won), dragging the preview
to dismiss, the landscape layout (menu beside the preview) and drag-to-select across rows.

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
