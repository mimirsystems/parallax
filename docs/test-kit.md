# The test kit

Up: [facade](facade.md) · See also: [widgets](widgets.md), [GPUI Kit ledger](../third_party/gpui-kit/PORTED.md)

`parallax::test`, behind the `test-support` feature (an app's `[dev-dependencies]` turn it on), renders a view in
GPUI's headless test window and drives it as a user does: `find`, `click`, `double_click`, `hover`, `scroll`, `drag`,
`press("cmd-a")`, `input("text")`, `wait_for`, and `ElementSnapshot`s (role, label, value, checked, focused, bounds) of
what an element last painted. Ported from [GPUI Kit's test kit](https://github.com/longbridge/gpui-kit) (`e226cb2`);
its own testing guide describes the same API.

- Run a test with `#[parallax::gpui::test]`; import `parallax::test::{TestWindowExt, TestAppContextExt, ElementSnapshot}`.
- Register an element with `.test_support()` (`parallax::TestSupportExt`) before `.track_focus(..)`. Without the feature
  it returns the element unchanged, so production code can keep the call. Its state comes from the element's native
  accessibility properties; there are no test-only setters.
- GPUI Kit's own tests for the kit are in [third_party/gpui-kit/tests/test-kit/](../third_party/gpui-kit/tests/test-kit/),
  copied, not built: they drive its component crate. Our widgets register nothing yet; their tests keep reading the
  accessibility tree through `a11y-table`.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
