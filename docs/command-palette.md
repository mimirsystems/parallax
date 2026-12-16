# Command palette

Up: [widgets](widgets.md) · See also: [data table](data-table.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax-command-palette` (`plugins/command-palette`, on the facade and `parallax-kit-base`): a search field over a filtered
list of commands, with groups, separators, match highlighting, a key binding hint for each `Action` and keyboard navigation.
Ported from GPUI Kit (`e226cb2`): `Command`, `CommandState`, `CommandItem`, `CommandGroup`. Call
`parallax_command_palette::init(cx)` at start-up.

- The search field is our [`TextField`](widgets.md) (its `Field` part drawn bare, the search icon its `leading` slot); the list is
  `parallax-kit-base`'s `VirtualList` with the theme's scrollbar; the key hint is the text menus show (`menu::shortcut_text`).
- Strings: `Text::CommandPlaceholder` and `Text::CommandEmpty`.
- Left out: the spinner while `set_loading` (the flag stays), the field's `aria_label` option, `Size`, and the overscroll bounce
  (the fork's own, patch 0017).

Touch: no touch code of its own; rows react to hover and click, so a tap confirms. To check on phones: the search field with the
soft keyboard, row height against the touch target.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
