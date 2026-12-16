# Inspector: live style editing

Part of the [layout inspector](inspector.md) (debug builds).

A pinned element's style shows under its rows as fields, like a browser's DevTools
([style_edit.rs](../crates/widgets/src/inspector/style_edit.rs)): size, padding, margin, gap, colours, text size,
border, radius, opacity, the first shadow, display, flex and grid. Numbers are spin buttons (arrows ±1, Shift+arrows
±10, or type), colours unfold a colour picker, a choice steps to the next builder call on click. An edit lands on the
next frame, no rebuild. An edited field gets **Reset**; **Reset all** and **Copy as code** appear once anything is
edited, the code (shown too) is one builder call per line, ready to paste: `.pt(px(16.))`, `.rounded_tl(px(12.))`,
`.bg(rgb(0x1e1e2e))`, `.flex_col()`, `.shadow(vec![BoxShadow { … }])`.

It writes through GPUI's own hook, as Zed's div inspector does: `Div::request_layout` takes the active element's style
from its `DivInspectorState`, written with `Window::with_inspector_state`. The style is the truth; controls follow it.
Limits: edits live while GPUI keeps the element picked (picking another drops them, and the source style returns);
GPUI holds the picked element's style, so the app's own style changes to it wait until then; lengths edit in px
(rem and fraction values show resolved); only a `Div`'s base style (no hover or active styles).

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
