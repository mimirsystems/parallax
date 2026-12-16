# AccessKit fork crates

GPUI's desktop backends use AccessKit's adapters, and native views in the accessibility tree need hooks inside them
([desktop-a11y.md](desktop-a11y.md)). The owner chose fork crates over an AccessKit PR (2026-11-28):
Parallax publishes `parallax-accesskit-macos` and `parallax-accesskit-windows`, built the way the
[GPUI fork crates](gpui-fork-crates.md) are, pristine source plus patches, and `parallax-gpui-macos` / `-windows` depend
on them ([patch 0090](../patches/0090-desktop-accesskit-fork-crates.patch)). Linux too (owner, 2026-11-29): its AT-SPI
fixes live in `accesskit_atspi_common`, which gpui_platform_linux reaches only through `accesskit_unix`, and a `[patch]` never
reaches crates.io users, so both are forked: `parallax-accesskit-unix` depends on `parallax-accesskit-atspi-common`
(AccessKit patch 0010) and `parallax-gpui-linux` on `parallax-accesskit-unix`
([patch 0095](../patches/0095-linux-accesskit-fork-crates.patch)).

## Layout

| Path | What |
|---|---|
| [`third_party/accesskit/upstream/`](../third_party/accesskit/upstream/) | `accesskit_macos` 0.27.3, `accesskit_windows` 0.35.3, `accesskit_unix` 0.24.2 and `accesskit_atspi_common` 0.21.2 (the AccessKit 0.25 line, GPUI's own) as crates.io ships them, and `UPSTREAM`: each crate's version, `.crate` sha256 and tag. Never hand-edited |
| [`third_party/accesskit/patches/`](../third_party/accesskit/patches/) | `NNNN-*.patch`, paths relative to `upstream/` (`a/accesskit_macos/src/node.rs`), applied in order. A series of its own: never filed upstream, numbered apart from `patches/` |
| `build/accesskit-patched/` | pristine + patches, made by [apply-patches.sh](../scripts/apply-patches.sh) (generated) |
| `build/parallax-gpui/parallax-accesskit-*` | the fork crates, made by [fork-crates.sh](../scripts/fork-crates.sh) beside `parallax-gpui*`, one workspace, so [publish-fork.sh](../scripts/publish-fork.sh) packages and publishes them in dependency order |

The patches (headers say why; ported AccessKit fixes are named "Port AccessKit #NNN"):

| Patch | Does |
|---|---|
| 0001 | dependencies and code gated on the crate's OS, so the fork workspace packages on Linux |
| 0002 | Windows: a native view's UIA provider (a WebView2 page) is its placeholder's child |
| 0003-0006 | Windows: UIA `HeadingLevel`; `SizeOfSet` only for sets and items; a clickable spin button has Invoke; a missing range bound is ARIA's default or unbounded, not 0 |
| 0007 | Windows: those four as rows of a test on AccessKit's own harness (CI's windows-touch runs it) |
| 0008 | macOS: a native view's `NSView` is its placeholder's child, in reading order |
| 0009 | dropped at 0.27.3: AccessKit #782 (live updates for non-label nodes on macOS) ships in it |
| 0010 | Linux: accesskit_unix depends on `parallax-accesskit-atspi-common` (a manifest change only) |
| 0011-0014 | Linux (atspi_common): a node's level is the `level` attribute (+1, an h1 is 1); only sets and items have `setsize`; a slider, scroll bar or progress bar without bounds is 0..100 (Windows 0006's table). 0013 (Port AccessKit #788: a disabled node is not enabled) dropped at 0.21.2, which ships it |
| 0015 | Linux: those four as rows of a test on AccessKit's adapter harness (CI's linux row runs it) |
| 0016 | AccessKit #821's test: adapters activated out of id order are found and removed (the fix ships in 0.21.2 / 0.24.2; only the test is ours) |
| 0017 | Linux: `invalid`, `has_popup`, `auto_complete`, `busy` as AT-SPI states (`InvalidEntry`, `HasPopup`, `SupportsAutocompletion`, `Busy`) and "haspopup" / "autocomplete" attributes (GPUI patch 0108's setters); rows in 0015's test |
| 0018 | Windows: `invalid` as UIA `IsDataValidForForm` false and ARIA "invalid", `auto_complete` as ARIA "autocomplete"; rows in 0007's test |
| 0019 | macOS: "AXInvalid", "AXHasPopup" / "AXPopupValue", "AXAutocompleteValue", "AXElementBusy" through `accessibilityAttributeValue:` (`cargo check` on the Mac; VoiceOver by ear is an owner check) |
| 0020 | Linux: custom actions (GPUI patch 0120) on the AT-SPI Action interface after click: named and described by their description, `DoAction` sends AccessKit `CustomAction` with the id; rows in 0015's test |
| 0021 | macOS: custom actions (GPUI patch 0120) as `NSAccessibilityCustomAction`s targeting the node's element (`custom_actions.rs`), VoiceOver's actions menu (`cargo check` on the Mac; by ear is an owner check) |
| 0022 | Linux: range widgets' and combo boxes' string `value` (a role table: slider, spin button, progress, meter, scroll bar, combo box; never buttons or text inputs) (`aria_value`: combobox selection, spin button segment, slider `aria-valuetext`) as the AT-SPI `"valuetext"` object attribute (W3C Core-AAM; Orca's `AXValue.get_current_value_text` and `_get_combo_box_value` read it first), with `object:attributes-changed` (and `Property::Value` when numeric) on change; rows and event test in 0015's test |
| 0023 | Windows: a clickable node with `has_popup` and no `expanded` state (a dialog opener) has Invoke, as Chromium's; AccessKit left it only a LeafNode ExpandCollapse that cannot press it (upstream #27); rows in 0007's test |

Hooks follow the GPUI rule ([patch rules](rules/patches.md), patch rule 4): new code in new files
(`native_views.rs`), small hooks into AccessKit's. Licence: AccessKit's `MIT OR Apache-2.0`, unchanged; each crate
ships `LICENSE-MIT`, `LICENSE-APACHE` and `LICENSE.chromium` (AccessKit's node code derives from Chromium's). Ledger:
[third_party/accesskit/PORTED.md](../third_party/accesskit/PORTED.md).

## Versions

`<AccessKit version>-parallax.gpui.<the parallax-gpui version, "-parallax." made ".">`, e.g.
`0.27.3-parallax.gpui.0.3.1.0.gpui.20261209.2.g322df1c` for `parallax-gpui`
`0.3.1-parallax.0.gpui.20261209.2.g322df1c`: one revision for the whole fork
([fork-version.sh](../scripts/fork-version.sh) `fork_accesskit_version`). The fork's content hash covers
`third_party/accesskit/upstream/UPSTREAM` and these patches too, so changing one means `fork-version.sh bump`, as for
a GPUI patch ([gpui-fork-versions.md](gpui-fork-versions.md)). The GPUI crates pin them exactly; GPUI's manifest change
([patches/gpui/0090](../patches/gpui/0090-desktop-accesskit-fork-crates.manifest.patch)) takes any revision's build.

## Making a patch

As for GPUI ([patches.md](patches.md)), in `build/accesskit-patched/`: run `apply-patches.sh`, `git init` and commit
there, edit, `fork-crates.sh`, check (macOS: `cargo check` on the Mac; Windows: `cargo check --target
x86_64-pc-windows-gnu -p parallax-accesskit-windows --manifest-path build/parallax-gpui/Cargo.toml`; Linux: `cargo
test -p parallax-accesskit-atspi-common` with the same manifest), then
`git diff` into the next numbered patch, header first.

## Sync

When upstream GPUI moves to a new `accesskit_macos` / `accesskit_windows` / `accesskit_unix` version, patch 0090's or
0095's manifest hunks stop applying: run `scripts/sync-accesskit.sh <crate> <version>` (crates.io, checked against the
index's checksum; with accesskit_unix, also the `accesskit_atspi_common` its lock resolves, and patch 0010's pin),
rebase the patches, drop any AccessKit itself now has, and update the ledger's tags. Parallax 0.7.0 moved to the 0.25 line
(the ports of #782 and #788 were dropped, #821 kept as a test). Official GPUI is on 0.25 too since
`dbda355`, so the patch that kept it there from 0.7.1 to 0.9 is gone ([CHANGELOG](../CHANGELOG.md), 0.7.1).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
