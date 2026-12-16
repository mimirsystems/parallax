# Accessibility: native views in the tree (patch 0076)

Part of [a11y-core.md](a11y-core.md): how a `NativeView` ([native-view.md](native-view.md)) shows in GPUI's AccessKit
tree. Tests: `native_view::a11y::tests` (they play the updates through `accesskit_consumer`, as every adapter does),
run with [patch-test.sh](patch-tests.md).

Each `NativeView`'s element is a placeholder node: id `("native-view", n)` under its parents, its bounds,
`Role::Group` or `view.set_accessibility_role(role)`, `view.set_accessibility_label(label)`, and `Focus`. Two ways
the view's content gets in:

- **Graft:** `view.set_accessibility_tree(Some(tree_update), cx)?` with the view's whole tree (CEF's accessibility
  handler, say); a tree AccessKit could not take (no `tree`, a root, focus or child it lacks) is refused with
  `InvalidGraft`. The placeholder becomes a graft node and the tree goes to the adapter after the window's, whenever
  it changes or its node comes back; `view.on_accessibility_action(|request, window, cx| …)` gets its actions. A
  focused view's graft node is the tree's focus only once the adapter holds its tree (AccessKit's consumer panics
  otherwise): until then the root is, and a focus-only update follows the tree.
- **Platform stitching:** before each tree update the platform window gets
  `PlatformWindow::a11y_native_views(&[NativeViewA11yNode { node_id, view }])`, the placeholders without a graft
  (a grafted one is never passed: its graft is its content); an adapter puts the platform view at `node_id` (Android `addChild`, iOS `accessibilityElements`, web `aria-owns`, macOS and
  Windows: [desktop-a11y-native-views.md](desktop-a11y-native-views.md)).
  `window.a11y_native_view_nodes()` returns the same list.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
