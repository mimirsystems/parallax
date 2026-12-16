# Card and avatar

Two display widgets of the [lists](widgets-lists.md) batch; styling contract: [widgets-styling.md](widgets-styling.md).

## Card

[`Card`](../crates/widgets/src/card.rs): a surface (`colors.surface`, a border, `shadow.sm`, `radius.lg`, padding
`lists.card_padding`) with `header`, `media` (edge to edge, clipped to the corners), content (children) and `footer`
slots, after Flutter's `Card`. Without a click it is a named group whose children are read and reached one by one;
with `on_click` the whole card is one button (Tab, Enter, Space, pointer, tap, a screen reader's Click), so a
pressable card holds no other controls. `disabled(true)` mutes it.

| Parts (`CardPart`) | States | Motion (`CardMotion`) |
|---|---|---|
| `Root` (also GPUI `Styled`), `Header`, `Media`, `Content`, `Footer` | `Hovered`, `Pressed`, `FocusVisible`, `Disabled` | `highlight` (`theme.motion.hover`) |

## Avatar

[`Avatar`](../crates/widgets/src/avatar.rs) (gpui-kit's `gpui-base` and component avatars): the picture at `src`,
falling back to the name's initials (first letters of two words, else two letters) or the `icon` slot when there is
none or it fails to load. Sizes are rows of `lists.avatar_sizes` (`AvatarSize::{XSmall … XLarge, Custom}`). A status
dot (`AvatarStatus` → a colour role) or any `status_slot` sits at the bottom trailing corner. Screen readers read an
image named by the name and status ("Jason Lee, online"; `accessibility_label` for other languages); an avatar with no
name is decorative (hidden). [`AvatarGroup`](../crates/widgets/src/avatar.rs) overlaps avatars, the first on top,
shows `limit` (3) of them and a "+N" avatar read as "N more", mirrored in RTL.

| Parts (`AvatarPart`) | States | Motion |
|---|---|---|
| `Root` (also GPUI `Styled`), `Image`, `Fallback`, `Status` | none of its own | none (no transitions) |

## Parity

| Feature | gpui-kit | Flutter | React Native | Parallax |
|---|---|---|---|---|
| Card slots, pressable card | — | `Card`, `InkWell` | — | present |
| Card elevation levels, outlined variant | — | `Card.outlined`, `elevation` | — | by part style (`shadow`, `border`) |
| Avatar image, initials, icon fallback | present | `CircleAvatar` | — | present (with load-failure fallback) |
| Per-name identity colours | OkLCH hue ring | — | — | deferred: the theme has no categorical palette yet; colour with `AvatarPart::Fallback` |
| Status dot / badge | — | — | — | present (dot or a slot; `Badge` fits the slot) |
| Group with "+N" | `AvatarGroup` (ellipsis) | — | — | present |

Tests: [card/tests.rs](../crates/widgets/src/card/tests.rs), [avatar/tests.rs](../crates/widgets/src/avatar/tests.rs)
(gpui-kit's initials and limit tests as rows, names, the styling contract).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
