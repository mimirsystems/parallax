# Widget overlays: root, popup, positioner, focus trap, popover

The layer widgets draw above the app, ported from gpui-base ([ledger](../third_party/gpui-kit/PORTED.md)). Overview:
[widgets.md](widgets.md). Batch 2's select, combobox, menu, tooltip, dialog and sheet build on these pieces.

| Piece | Use it for | API |
|---|---|---|
| [`Root`](../crates/widgets/src/root.rs) | The window's root view: app content, then each `RootPlugin`'s overlay above it (dialogs, sheets, toasts) | `Root::new(view, window, cx)`; `Root::register_plugin(cx, build)` once per app, before windows open; a plugin `impl Render + RootPlugin` (`prepare`, `style`, `decorate`, `has_open_layers`); `Root::read/update(window, cx)` (`Error::NoRoot` otherwise), `root.plugin::<V>()` |
| [`Popup`](../crates/widgets/src/popup.rs) | Anything anchored to a trigger (popover, menu, select list, date picker) | `Popup::new(id, trigger).anchor(Anchor).offset(px).boundary(bounds).on_position(f).content(el)`; the anchor names the side and alignment (`TopLeft`: below, start-aligned) and the popup flips like `Positioner::side`; content is capped at the room left (see below); paints through GPUI's `deferred` at `POPUP_PRIORITY`, occluding what it covers; `follow_active_item(&scroll, before, after)` keeps a list's active row in view |
| [`Positioner`](../crates/widgets/src/positioner.rs) | Placing an element by a trigger's bounds | `Positioner::side(trigger).placement(Placement).align(Align).offset(px)` flips to the other side when it does not fit, else the roomier side, then clamps; `Positioner::corner(anchor, point)` clamps without flipping; `.boundary`, `.margin`, `.occlude`, `.on_position(\|ResolvedPosition\| …)` with `bounds`, `placement` and `available`; `available_size` and `max_size` are the pure rules |
| [`FocusTrapElement`](../crates/widgets/src/focus_trap.rs) | Modal surfaces: Tab cycles inside | `el.focus_trap(id, &container_handle)`; Root's Tab/Shift-Tab keep focus in the innermost trap holding focus |
| [`GlobalState`](../crates/widgets/src/global_state.rs) (crate-internal) | Knowing which popups are open | `register_deferred_popover(cx)` returns a token held while open (drop closes it); `has_deferred_popover_after(&token, cx)`: a popup opened from inside this one is open |

Placement rule (gpui-base's, unchanged): the preferred side if the popup fits, else the opposite side if it fits,
else the side with more room. Alignment `Start`/`End` follows `LayoutDirection` (set it with
`LayoutDirection::Rtl.set_global(cx)`; left to right until the app sets it).

Room (React Aria's `getAvailableSpace`, [ledger](../third_party/react-aria/PORTED.md)): every popup keeps
`size.overlay_margin` from the window edge, plus the window frame and `window.insets()`: the safe area (notch, status
bar, home indicator) and the on-screen keyboard, so a dropdown above a raised keyboard opens upwards. `Popup` caps its
content, before measuring, at the roomier of the preferred side and its opposite (`max_size`); there the placement rule
puts it without overflow. A surface that may be taller sets `overflow_y_scroll()` (it then shrinks and scrolls);
Popover's does. A list moving its active row calls `follow_active_item`.

## Popover

```rust
Popover::new("filters")
    .accessibility_label("Filters")                     // the dialog's accessible name
    .accessibility_id("filters")                        // its stable id for platform dumps and UI tests
    .anchor(Anchor::TopLeft)                            // parallax::gpui::Anchor; which corner hangs from the trigger
    .trigger(Button::new("open").child("Filters"))     // any `Selectable` element
    .content(|state, window, cx| div().child("…"))
```

| Input | Result |
|---|---|
| Click or tap on the trigger, Enter or Space on it | Opens; focus moves into the content (a tab group) |
| Escape in the content | Closes; focus returns to what had it (the trigger) |
| Press or tap outside | Closes, unless it lands in a popup opened from inside |
| Screen reader | The trigger's node offers Click (each Click toggles; GPUI answers it with a press at its centre) and is expanded while open; the content is a `Dialog` node with the label and `.accessibility_id(id)` (UIA `AutomationId`, `AXIdentifier`, AT-SPI `AccessibleId`) |

`PopoverState` keeps `open` and a `reveal` motion (0 to 1): open runs `theme.motion.open`, close
`theme.motion.close`, and the content stays drawn while it fades out (`is_shown`); under reduced motion it lands in
one frame. The surface is `material.surface` with `colors.border`, `radius.lg`, `shadow.md` and
`size.overlay_padding`, `size.overlay_offset` from the trigger; `.appearance(false)` drops that look so the content
draws its own panel. Controlled use: `.open(bool)` plus `.on_open_change(f)`; `.default_open(true)` starts open.

| Parts (`PopoverPart`) | States it sets | Motion (`PopoverMotion`) |
|---|---|---|
| `Surface` (the dialog panel); GPUI `Styled` styles the box around the trigger, the trigger is the app's element | `Open` (not while fading out) | `open`, `close` (`theme.motion.open`, `close`) |

Styling contract: [widgets-styling.md](widgets-styling.md).

### Parity

| Feature | gpui-kit | Flutter | React Aria / Radix | Parallax |
|---|---|---|---|---|
| Flip to the other side | component `dropdown_positioner` | `MenuAnchor` | `calculatePosition` / `avoidCollisions` | present |
| Max size from the room left, content scrolls | component menu `max_h` | popup route constraints | `maxHeight` / `--radix-popper-available-height` | present |
| Safe area and keyboard insets | — | `MediaQuery.padding`, `viewInsets` | visual viewport / `collisionPadding` | present |
| Unstyled surface | `appearance(false)` | — | Radix unstyled `Content` | present |
| Arrow | yes | — | `Popover.Arrow` | deferred: `on_position` gives the side and trigger bounds |
| `aria-haspopup="dialog"` on the trigger | — | — | yes | not built: needs a `has_popup` setter |
| Closed content inert while fading out | — | — | Presence | deferred: lasts one `motion.close` |
| Close when the trigger scrolls away | — | — | `useCloseOnScroll`, `hideWhenDetached` | deferred: a touch outside already closes |
| Tray (bottom sheet) on phones | — | modal routes | Spectrum Tray | deferred: a later phase |

Tests: `cargo test -p parallax-widgets popover` (gpui-base's rows plus keyboard, touch, motion and tree rows).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
