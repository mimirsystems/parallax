# Donux look

`Look::Donux` ([donux.rs](../plugins/looks/src/donux.rs)) is GNOME's design language (GTK 4 + libadwaita) as theme
data over [parallax-widgets](widgets.md); [looks.md](looks.md) says how looks plug in. Everything is solid:
libadwaita draws no glass, so the scrim is the only translucent surface. Corners are `CornerShape::Circular`
([corner-shapes.md](corner-shapes.md)). Try it: `--look donux` in the widgets example.

**Measured, not guessed.** Every size, colour, corner and font below was read from GNOME 51's own widgets: the GTK
reference app's catalogue ([refapps.md](refapps.md)) on GTK 4.24.2 and libadwaita 1.10.0 (the current stable
releases) in a Fedora 45 container under a headless mutter, drawn by GTK's renderer and sampled per pixel in sRGB, its
bounds and fonts read from the widget tree. Only numbers are taken. libadwaita's 1.10.0 stylesheet and GTK's 4.24.2
sources are read for values only, as facts (LGPL: nothing copied; [ledger](../third_party/libadwaita/PORTED.md));
where a pixel and a source disagree, the pixel wins. Sheet rows: [sheets.rs](../plugins/looks/src/donux/sheets.rs).

| Group | Light / dark, what was measured | Source |
|---|---|---|
| Buttons | 34 high, text 17 in, radius 9, bold label; pill 44 high, 32 in; circular 34. Fill e6e6e7 / 39393c, hover dcdcdd / 434346, press bebec0 / 646467 (the foreground at 10, 15, 30 %). Suggested 3584e4, hover 4a91e7, press 2a6ab7. Flat hover ececed / 323235, press dadadc / 464649. Destructive f2d5d6 / 4c3335 with c30000 / ff938c text. Disabled: half opacity | measured; `_buttons.scss` |
| Toggles | switch 46 × 26, knob 20 inset 3, track dcdcdd / 434346 off and the accent on, the dark knob d2d2d2; check box and radio 20 with a 2 ring (check radius 6, radio dot 8) | measured; `_switch.scss`, `_checks.scss` |
| Entries, groups | entry 34, radius 9, the button fill; `.error` f5e1e1 / 3e2e30; toggle group 34, inset 3, radius 9, the active toggle radius 6, ffffff / 616163 | measured |
| Ranges | scale trough 4, knob 20; progress and level bars 8, rounded only at their ends; discrete blocks square, 2 apart; full level 2ec27e / 26a269 | measured; `_level-bar.scss` |
| Lists | boxed-list rows 54 + a 1 separator, text 14 in, radius 12; expander rows the same | measured; `_lists.scss` |
| Bars | header bar 46, title bold (a client-decorated window's own title bar too, in the header bar colour: `title_bar_fill: Bar`); tab bar 40 with 34 tabs, radius 9; sidebar 200 wide, rows 36 | measured |
| Surfaces | alert 300 wide, radius 18, fafafb / 36363a; floating dialog radius 15; popover and menu radius 15, 6 inside, rows 32, tail 12, ffffff / 36363a; bottom sheet top radius 15, the window colour; toast 46 high, 505053, bold title, 24 above the bottom; banner 46, d5d5d7 / 3d3d42, bold title; scrim 000006 at 14 % / 50 % | measured; `_dialogs.scss`, `_popovers.scss` |
| Focus | a 2 ring, 2 outside the border, the accent at 50 % (80 % under high contrast) | `_colors.scss` |
| Type | Adwaita Sans 11 pt (14.667 px, line 1.23); title-1 26.5 ultra-bold, title-4 17.3 ultra-bold, caption 12.0, caption-heading 12.0 bold, monospace Adwaita Mono; named, not bundled (~0.9 MB a style; GNOME desktops have it) | measured; adwaita-fonts README |
| Colours | window, view, header bar, sidebar, card, dialog and popover colours per appearance, the nine accents, border and dim opacities | CSS Variables page; measured |

## Motion

Recorded at the frame clock under llvmpipe, which drops frames; each recording matched its source within a frame or
two, so the source's numbers are used. To retune: `motion()`.

| Token | GNOME behaviour | Value | Source |
|---|---|---|---|
| `dialog` | AdwDialog's floating sheet scales 0.8 → 1 and fades, and springs back closing; settles in about 290 ms | spring ratio 0.62, stiffness 500 | `adw-floating-sheet.c` |
| `open`, `close` | popovers, menus and other popups reveal | 250 ms ease-out-cubic | `gtkrevealer.c` |
| `sheet` | AdwBottomSheet slides up | spring 0.8, 400 | `adw-bottom-sheet.c` |
| `swipe` | AdwNavigationView push and pop, critically damped | spring 1, 1000 | `adw-navigation-view.c` |
| `toggle` | GtkSwitch's knob; recorded 166 ms with its colour | 100 ms ease-out-cubic | `gtkswitch.c` |
| `hover`, `indicator` | colour, background and ring changes | 200 ms ease-out-quad | `_common.scss` |
| `bar` | reveals (banner, expander body); the toast settles in about 200 ms | 250 ms ease-out-cubic | `gtkrevealer.c`, `adw-toast-overlay.c` |

## How it is checked

`scripts/gtk-ref.sh measure` and `record` produce the numbers and `scripts/gtk-ref-measure.py` reads them
([refapps.md](refapps.md)). In Rust, `donux::tests::sizes_are_the_measured_values` holds every size token, and the
widgets example's `donux_matches_gnomes_sizes` opens its catalogue pages (`--page`, the reference app's ids) in Donux
and holds the drawn boxes to GNOME's within 1 px. The goldens ([looks-checks.md](looks-checks.md)) catch drift.
`donux::tests` also checks WCAG ratios in both appearances and contrast levels, the accent table and a sheet row for
every widget.

## Findings

- The focus ring is the accent at 50 %: 2.2:1 on the window in light. That is GNOME's own value; the tests hold it to
  2:1 (3:1 under high contrast, where GNOME uses 80 %).
- White on the default accent (3584e4) is 3.77:1 and dim text at 55 % is 3.2:1 in light: large-text grade, held to 3:1.
- Adwaita has no outline button: `Outline` is the default (filled) button.
- A control's node, and so a banner or toast holding buttons, includes Linux's 48 px touch target (the behaviour
  table): our banner is 60 high where GNOME's is 46; the drawn buttons are 34.
- The goldens load only Noto Sans Regular, so bold labels render regular there.

## Not matched yet

The view switcher, tab bar, sidebar and split views have catalogue pages in the reference app only; the scrolled
header shade and AdwCarousel's own spring (ratio 1, mass 0.5, stiffness 500, `adw-carousel.c`) are not tokens yet.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
