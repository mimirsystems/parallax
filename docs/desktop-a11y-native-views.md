# Native views in the desktop accessibility tree

Every `NativeView` is a placeholder node in GPUI's tree ([a11y-core.md](a11y-core.md#native-views-patch-0076)). On
the desktop the view's own content gets there one of two ways, per OS (owner decision, 2026-11-28):

| OS | How | Where |
|---|---|---|
| macOS | the attached `NSView` is the placeholder's child in `accessibilityChildren` (reading order), the placeholder its `accessibilityParent`; hit tests and focus there go into the view | [patch 0093](../patches/0093-desktop-a11y-native-views.patch) (`NativeViews::a11y_views`) + AccessKit patch 0008 |
| Windows, a view's own UIA provider | the provider is the placeholder's `FirstChild` / `LastChild`; `ElementProviderFromPoint` and `GetFocus` ask its fragment root. **WebView2's does not fit yet** (below) | patch 0093 (`a11y_native_views.rs`) + AccessKit patch 0002 |
| Windows, swap chain | no provider of its own: graft only | — |
| Wayland | graft only: AT-SPI's Socket/Plug embedding is not in `accesskit_unix` | core's graft (0076) |
| any | `view.set_accessibility_tree(Some(update), cx)` grafts the view's own tree (CEF's accessibility handler); a grafted view is not stitched too | core (0076) |

## Using it

- **macOS:** nothing to do: every attached view without a graft is listed. Give the placeholder a label and role
  (`set_accessibility_label`, `set_accessibility_role`); the `NSView` answers for its own content (a `WKWebView`
  does).
- **Windows:** `parallax::windows::set_native_view_automation_provider(&view, Some(provider))`; GPUI keeps it until the
  view drops (or `None`) and hands it to the adapter at once. The view's fragments must answer their own navigation,
  their parent and siblings included. **WebView2 (open):** with
  `ICoreWebView2CompositionController2::AutomationProvider()` stitched in (CI run 46224569430), UIA reached the
  page's root, a `Pane` with no bounds and no children whose next sibling was the placeholder again, so a tree walk
  never ended: the provider navigates as if it were the HWND's own child. Microsoft documents only "returns the
  Automation Provider for the WebView", so examples/native-view does not stitch it; a WebView2 page needs a graft
  (its DevTools accessibility tree) or more work on how WebView2 expects to be hosted.
- **Never under AccessKit's lock.** Both adapters decide under their own lock or borrow and call the view only
  after dropping it (AccessKit patches 0002, 0008): a view's provider may marshal into the window's thread (Windows,
  an STA blocked in a tree update) or ask our view back (macOS, a second `borrow_mut`). On Windows the
  `native_view_outside_tree_lock` rows of patch 0007 check it on AccessKit's UIA harness; on macOS it is by
  construction (`native_views::Answer`).
- **Grafts:** pass the view's whole `TreeUpdate` each time it changes; actions come back through
  `on_accessibility_action`. `native-view --graft` grafts the one demo page every target shares (a heading, a link,
  a "Sign in" button; [examples-native-view.md](examples-native-view.md#accessibility)).

## Checked by

[a11y-checks.sh](../scripts/a11y-checks.sh) ([a11y-checks.md](a11y-checks.md)): `native-view-graft` (Wayland, AT-SPI:
`--graft`'s page in place, then its button's click relabelling it "Signed in", in CI's `linux-touch`), `native-view-stitched` (macOS: the `NSView` under
its placeholder, recorded by the owner, [desktop-a11y.md](desktop-a11y.md#macos-owner-check)). Windows has no row
until WebView2 fits.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
