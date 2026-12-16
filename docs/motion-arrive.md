# Arrive: glass that materialises

G19, [arrive.rs](../crates/motion/src/arrive.rs). Glass is never half there, so it does not fade in: a small clear bead
with a thick edge swells from where it was called to where it belongs, thinning its edge and frosting over as it lands;
run `k` back to 0 and it leaves the same way. Ported from the owner's glass shader (private) @ 8bba8d9 (`arrive` and
`settle`, [ledger](../third_party/owner-glass/PORTED.md)). Overview: [motion.md](motion.md).

```rust
let arrive = Arrive::new(BackdropMaterial::glass(), 0.22);   // the settled glass and shadow strength
let frame = arrive.frame(k, origin_offset);                   // k from any driver; origin: the call point from its place
div().material(frame.material)                               // frost, milk, shine, edge, bezel and depth at k
// scale the element by frame.scale about its centre, move it by frame.offset, scale its shadow alpha by frame.shadow
let text = settle(k);                                         // opacity, blur and input for what is written on it
```

| `k` | frost | milk | bezel, depth | size |
|---|---|---|---|---|
| 0 | 0 | 0 | settled + 20, + 26 (a thick bead) | 0.35 of settled |
| 0.5 | quarter | half | + 10, + 13 | 0.675 |
| 1 | settled | settled | settled | 1 |

- `k` past 1 (a spring's overshoot) clamps the material and lets the size overshoot, as the source's unclamped `s`.
- `settle`: the writing arrives a beat after the glass (opacity over `k` 0.45 to 0.95, blurred up to 8 px until then,
  input from 0.8) and leaves a beat before it.
- It is a pure function of `k`, so a [`Motion<f32>`](motion-values.md) drives it through a spring or a timing and asks
  for frames only while it moves. Popovers and menus anchored to a trigger use the morph of
  [widgets-glass.md](widgets-glass.md) instead; arrive suits what has no anchor: a glass `Toast` and a centred glass `Dialog` arrive by it
  ([widgets-glass.md](widgets-glass.md)), with frames only while their presence moves.
- Dropped from the source: the pane's own centre and size (the element's bounds take them).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
