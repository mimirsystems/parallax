# Motion hooks in GPUI: bounds history, opacity, paint transforms

Three small fork patches give [parallax-motion](../crates/motion/) what GPUI lacks for layout transitions,
shared-element (hero) transitions and zooms. Everything else those need is upstream GPUI already. Rows:
[patch-list-motion.md](patch-list-motion.md).

## Bounds history (0096)

An element opts in by calling, in its prepaint, `window.record_bounds(id, bounds) -> Option<Bounds<Pixels>>`: it
records its window-space layout bounds for this frame under an `ElementId` the app picks (a hero tag, a list key)
and gets back the bounds recorded under that id in the frame before (`None`: it is entering). Any element can read
`window.previous_bounds(&id)` (the last drawn frame) and `window.recorded_bounds(&id)` (this frame so far).

- Ids are window-wide, not tree paths, so an element is found again after it moves to another parent or page.
  Flutter's `Hero` and Reanimated's layout animations need exactly that. Recording one id twice: the last wins.
- Records in a cached view carry over when its prepaint is reused; `transact` rolls them back.
- Cost: a `Vec` per frame, cleared without freeing, plus an id index built on the first lookup after a change, so
  each record's look-up of the frame before is O(1); frames with no records never allocate (tested).
- Bounds are layout bounds, before any paint transform. Code: `window/bounds_history.rs` in
  [the patch](../patches/0096-layout-bounds-history.patch).

A layout transition (Reanimated's `LinearTransition`) is a layout-transparent wrapper: `request_layout` returns the
child's layout id (as upstream `deferred` does), prepaint records the new bounds, takes the previous ones, and
prepaints the child under `window.with_element_offset(lerped.origin - bounds.origin, ..)`, so hitboxes follow; a
size change paints through a paint transform, or lays the child out again as a root at the lerped size.

## The flight layer: no patch

A hero flies above everything, at any rect, while both heroes keep their layout space. Upstream does it:
`deferred(flight).with_priority(n)` anywhere in the tree. Deferred draws prepaint after the whole tree, so the
flight's prepaint reads `recorded_bounds(&to)` this frame and the from-hero's last bounds, lerps the rect (Flutter's
`MaterialRectArcTween`/`RectTween`), builds the shuttle and calls `shuttle.prepaint_as_root(rect.origin,
rect.size.into(), ..)`, then paints it. This is Flutter's `Overlay` plus `Positioned.fromRect`: the shuttle is laid
out at the tweened size every frame, not scaled. `anchored()` is not used: it moves an element to fit the window, and a
hero may fly partly off screen. The heroes hide themselves (paint nothing, or opacity 0) while their layout stays, as
`Hero` keeps a placeholder of its size. Test: `a_deferred_flight_paints_above_at_recorded_bounds`.

## Subtree opacity (0097)

`window.with_element_opacity(Some(o), f)` and `window.element_opacity()` are public: a wrapper fades any child
without adding a layout box, as Flutter's `FadeTransition` does. Call it in prepaint and paint with the same value;
cached views below compare the two.

## Paint transforms (0098)

`window.with_paint_transform(transform, f)` paints everything inside `f` through a `PaintTransform { scale,
translation }`: `PaintTransform::scale_about(s, origin)`, `PaintTransform::translate(offset)`, `a.then(b)`.
Transforms compose with enclosing ones; `window.paint_transform()` reads the composed one. Call it in prepaint and
paint, like opacity, so cached views below key on it.

- How: primitives are moved in device pixels as they enter the scene (bounds, clip, radii, borders, blur; a sprite's
  own matrix is conjugated); paths are mapped before binning. No renderer or shader changes, so every backend
  shows it. Ancestors' clips stay where they are.
- Not transformed: layout, hitboxes (input lands on the layout box, Flutter's `transformHitTests: false`), recorded
  bounds, deferred draws inside the subtree. Scale ≤ 0 or not finite paints nothing (and keys a cached view below
  as hidden, so it repaints when shown again).
- Native views ([native-view.md](native-view.md)) move and resize with the transform, but their hitbox and occlusion stay on the layout
  box: while a native view is scaled or moved this way, input lands where layout put it, not where it is drawn.
- Limits: glyphs and images keep their unscaled raster, so they soften when scaled past 1. Rotation, skew and
  non-uniform scale came later with a matrix in every shader: [paint-transform-affine.md](paint-transform-affine.md) (0176–0178).
- Tests (`window/paint_transform/tests.rs` in [the patch](../patches/0098-paint-transform.patch)): every row paints exactly
  what the same subtree paints laid out at the target rect; nested transforms; paths; sprite matrices; cached views.

Options weighed for scale: a matrix on every primitive (every shader on wgpu, Metal and the web: rejected),
snapshot to a texture then scale (an offscreen pass per frame on every backend: rejected), lay out at the target
size (what heroes do; changes text wrapping, so not a zoom) and this CPU mapping (chosen).

## Run the tests

`scripts/apply-patches.sh && scripts/patch-test.sh bounds_history paint_transform` ([patch-tests.md](patch-tests.md)).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
