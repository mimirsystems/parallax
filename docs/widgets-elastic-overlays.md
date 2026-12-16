# Elastic overlay widgets

The generic (neutral) popover, menu, dialog, tabs, tab bar, app bar, bottom app bar, navigation drawer and floating
toolbar. They sit next to the OS-look widgets of the same names (`<widget>/elastic.rs`) and share one core,
[overlays.rs](../crates/widgets/src/overlays.rs).

- **Motion** is a pure function of a fixed-step clock: [`Tween`](../crates/widgets/src/overlays.rs) (the owner's
  cubic-beziers, retargeting from the value on screen), `Presence` (body plus staggered details: Overlap), `Travel` (one
  indicator whose leading edge moves first and trailing edge a beat later), and springs only where a finger drives
  (the drawer, the app bar's title). Any time can be replayed.
- **Look** is data: each widget returns `Piece`s (bounds in device px, a `Look`, a colour `Tone`, a `Hit`); one painter
  draws them with theme roles. Icons come from parallax-icons ([icons.md](icons.md)), by name or as a morph pair ([overlays.rs](../crates/widgets/src/overlays.rs)).
- **Numbers** are fields: `<Widget>Metrics` / `<Widget>Tuning` derived from `OverlayBase`, in `theme.parts.<widget>`.
  Each model's `rules()` is its geometry table (value, formula, reason); the harness checks it on every frame.
- **Never resizes with state**: triggers, rows, tabs and bars are one box in every phase; only surfaces grow from their
  anchor and indicators stretch while they travel.
- Harness: [overlay_kind.rs](../crates/widget-harness/src/subjects/overlay_kind.rs), one subject over all nine
  (`widget-harness`, picker names Popover to Toolbar).

---
*Last updated: 2026-12-08 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
