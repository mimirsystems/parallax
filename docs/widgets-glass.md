# Glass behaviours in the widgets

What a look can make its glass surfaces do beyond being glass. Each is a field of [`GlassTokens`](../crates/widgets/src/glass.rs) (`theme.material.glass`) whose default keeps
today's drawing, a pure rule in [glass.rs](../crates/widgets/src/glass.rs) or [glow.rs](../crates/widgets/src/glow.rs),
and one place a widget reads it. The renderer side is fork patch 0158 ([material.md](material.md)); the curves are the
owner's glass shader (private) @ 8bba8d9 ([ledger](../third_party/owner-glass/PORTED.md)). Only glass moves: a solid
material is returned as it is, so the Solid tier and reduced transparency draw what they always did.

| Row | Token | Reads it | Rule | Frames |
|---|---|---|---|---|
| G13 glow | `glow` (default on) | `Button` surface, a toggle's indicator, the segmented thumb: when the part's styles give it a built-in backdrop | `glow::Glow`: a press lights the glass at the finger (`BackdropMaterial::glow_at`); the held light eases up at 22/s, down at 5.5/s, and spreads 520 px/s from 34 px; a release blooms a tap (radius 46 + 520·age px, intensity `s·e^(-3.4·age)` after a 0.05 s rise) | only while light shows |
| G15 group | `merge` (9 px) | [`GlassGroup`](../crates/widgets/src/glass.rs), any container | children's backdrops melt into one smooth-union glass (`Styled::backdrop_group`, at most 16); members' shadows land above it, so give them to the group | none |
| G15 morph | `morph` (default off) | `Popover` surface, a trigger's top `Menu` | `morph_material`: the surface grows out of its trigger's rect (corner radius `radius.md`) as the reveal runs 0 to 1, and back on close | the reveal's own |
| G16 sheet | `sheet_full` (default none) | a bottom `Dialog` sheet with two or more detents | `detent_material`: one material row per detent (`material.sheet` below the largest, `sheet_full` at it), blended by the sheet's height while it is dragged | the drag's own |
| G17 edge | `edge_fade` (default 0) | `AppBar`; a bottom `TabBar` given `scrolls_under` or `hide_on_scroll` | `scroll_edge_material`: the bar's glass is masked from full at the outer edge to `1 - edge_fade` at the inner while content scrolls under it (`BackdropMaterial::mask`); `under` follows `motion.tint` (the tab bar: `theme.motion.bar`, while content is left below) | the tint's own |
| G18 stretch | `stretch` (default 0) | the sliding indicator of `Tabs` and `SegmentedControl` | `stretch`: along the faster axis of the indicator's spring velocity the bounds grow by 0.28 per px of pull and thin by 0.05 across it, the head where it is going | the indicator's own |
| G19 arrive | none: any glass `material.toast` or centred dialog `material.surface` | `Toast`, a centred `Dialog` | `arrive_material`: the glass swells in by its optics (parallax-motion's `Arrive` at the presence), unfaded, its content arriving a beat later (`settle`); a solid fades as before, and so does glass in a window that draws no blur (`MaterialTier::Solid`) | the presence's own |

## Notes

- **One glow slot.** A material has one glow, so the brighter of the held light and the newest tap shows. The source
  sums them and adds a breathing swell to the held light; both are dropped.
- **Where glass comes from.** A button, toggle or thumb glows only when its resolved part style has a backdrop: the
  app's or the theme sheet's `.part(ButtonPart::Surface, |s| s.backdrop(...))`, the theme's `material.control` for a
  segmented thumb. Nothing is added to a solid part.
- **Pull.** The source stretches a slider by how far a drag overshoots its end. A sliding indicator has no overshoot, so
  the pull is its speed times 0.06 s (`PULL_SECONDS`, Parallax's own constant); the 0.28, 0.05 and the centre shift
  are the source's. A look sets `stretch` to scale it.
- **A tab bar.** [`TabBar`](widgets-tabs.md)'s pill grows in place and does not slide, so G18 does not apply to it.
- **Arrive.** G19's curve is [motion-arrive.md](motion-arrive.md). The widgets take its material only: the bead's
  scale and the content's later `settle` need an element transform, so the content shows with the glass.

## Checks

Unit rows: `glow.rs` (tap and held curves, the part's light state, frames asked only while lit), `glass.rs` (morph,
detent blend, edge mask, stretch, arrive). Painted backdrops are not readable from the widgets' tests (the test platform's
`backdrops()` is crate-private in GPUI), so the picture itself is an end-phase check: the Gallery on a look with
`glow`, `morph`, `sheet_full`, `edge_fade` and `stretch` set, in the glass check row of the presets checks.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
