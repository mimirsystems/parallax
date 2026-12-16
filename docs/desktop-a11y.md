# Desktop accessibility: what works, what is patched, what is left

Upstream GPUI builds one AccessKit tree per window ([window/a11y.rs](../upstream/gpui/src/window/a11y.rs)) and
hands it to AccessKit's adapters, all Parallax fork crates ([accesskit-fork-crates.md](accesskit-fork-crates.md)):
`accesskit_unix` 0.24 on `accesskit_atspi_common` 0.21 on Linux (X11 and Wayland), `accesskit_macos` 0.27 on macOS
and `accesskit_windows` 0.35 on Windows (AccessKit 0.25's line, as GPUI).
Last full audit: Zed `ec7624f` (2026-11-28), with [a11y-checks.md](a11y-checks.md)'s dumps; native views:
[desktop-a11y-native-views.md](desktop-a11y-native-views.md).

## Per OS

| OS | Works upstream | Patched | Checked by |
|---|---|---|---|
| Linux (Wayland, X11) | roles, names, states, `click`, focus (`grab_focus`) and window focus, values | 0079 frame extents and screen coordinates; 0080 set position and size; 0081 password masking; 0091 level; 0092 SetValue steps; AccessKit patches 0011-0014 (level, set size, disabled, range bounds) | `a11y-checks.sh wayland` / `x11` in CI's `linux-touch`, `parallax-accesskit-atspi-common`' tests in CI's `linux` |
| Windows | roles, names, Invoke / Toggle / RangeValue, focus, window focus (`WM_ACTIVATE`) | 0080; 0081; 0091 level; 0092; AccessKit patches 0003-0006 (heading level, set size, spin button Invoke, range bounds) | `a11y-checks.sh windows` and `parallax-accesskit-windows`' tests in CI's `windows-touch` |
| macOS | roles, names, AXPress / AXIncrement / AXDecrement, focus with native views (`update_view_focus_state`) | 0081; AccessKit patch 0009 (#782: live labels announce); 0080 has no effect (no set position on macOS) | owner: [CHECK.md](#macos-owner-check) |

What the patches fix:

- **[0079](../patches/0079-linux-a11y-window-bounds.patch)**: upstream defines `a11y_update_window_bounds` but never
  calls it, and Wayland's was a no-op, so AT-SPI's frame had no extents (`-1` rect) and X11's screen coordinates were
  never set. Core now calls it after `a11y_init` and on every move and resize, as accesskit_winit does.
- **[0081](../patches/0081-a11y-password-mask.patch)** (security): `accesskit_consumer` 0.38 hands a
  `PasswordInput`'s value and text runs to every adapter unmasked. AccessKit #841 (0.39) is ported: every tree is
  masked as it leaves GPUI, grafts included, every character always; `gpui::PASSWORD_MASKING_CHARACTER` is the one
  mask character. Drop it once GPUI pins consumer 0.39+.
- **[0080](../patches/0080-a11y-aria-set-position.patch)**, **[0091](../patches/0091-a11y-level-from-one.patch)**:
  `aria_position_in_set` and `aria_level` count from 1 (ARIA), AccessKit from 0; an item's size moves to its
  container. Upstream's task list read "Write code, 2" and its `aria_level(1)` heading was level 2 to Narrator.
- **[0092](../patches/0092-a11y-set-value-steps.patch)**: AT-SPI's Value interface and UIA's RangeValue send only
  `SetValue`; a node whose listeners take only `Increment` / `Decrement` (upstream's counter) now steps once toward
  the value (Flutter's web incrementable rule, [a11y-core.md](a11y-core.md#setvalue-on-a-stepper)).
- **AccessKit patches 0003-0006** (Windows): a heading's level is UIA's `HeadingLevel` (Chromium's mapping); only sets
  and items have `SizeOfSet`, so a list item's label no longer says "of 3"; a clickable spin button has Invoke
  (AccessKit counted it a text input); a missing range bound is ARIA's default (slider, scrollbar, progress bar:
  0..100, widened to hold the value) or unbounded (`f64::MIN` / `f64::MAX`, UIA having no "none"), not 0, so the
  counter's range is no longer 0..0. AccessKit main 0977e030 has none of them.
- **AccessKit patches 0011-0014** (Linux, the same rules on AT-SPI): a node's level is the `level` object attribute
  Orca reads, an h1 is 1 (Chromium's mapping); only sets and items have `setsize`, so a list item's label no longer
  reads "of 3"; a disabled button is no longer `enabled` / `sensitive` (AccessKit #788, ported); a slider, scroll bar
  or progress bar without bounds is ARIA's 0..100 (a spin button stays unbounded). Main has only #788; patch 0016
  ports its #821 (two windows activated out of id order could not be found or removed).

## Gaps left

- **Roles are AccessKit's mapping:** `Role::Switch` is AT-SPI's "toggle button", `Role::Application` "embedded",
  as in Chromium's `ax_platform_node_auralinux` (ATK has no switch role), so they stay.
- **Unnamed window root:** a window without a title has an unnamed frame.

## macOS owner check

Not prepared on the owner's Mac now (its check folder was removed); a fresh check would: grant Accessibility to
Terminal once, run `scripts/a11y-checks.sh --record macos` to write `scripts/a11y-expected/ax/`, then VoiceOver
through upstream's example and `native-view` (the view read in order). ssh has no Accessibility (TCC) grant, so
agents only build there.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
