# Screen-reader custom actions

A row's extra actions (swipe actions, Move up/down) reach every screen reader as custom actions. Setter and other
properties: [widgets-a11y-props.md](widgets-a11y-props.md); the lists that use them: [widgets-lists.md](widgets-lists.md).

`aria_custom_action(id, label, listener)` ([0120](../patches/0120-a11y-custom-actions.patch)): a row's Delete, Archive.

| Platform | What the screen reader gets | How to invoke |
|---|---|---|
| Android | an `AccessibilityAction(id + FIRST_RESOURCE_ID, label)` each (Flutter's id scheme, `node.rs`) | TalkBack menu › Actions |
| iOS | a `UIAccessibilityCustomAction` each ([custom_action.rs](../crates/ios/src/custom_action.rs), Flutter's) | swipe up or down to it, double-tap |
| macOS | an `NSAccessibilityCustomAction` each (AK 0021) | VO-Command-Space |
| Linux | AT-SPI Action entries after click, named by the label (AK 0020) | Orca's actions list, Accerciser |
| Web | a `<button aria-label=label>` each, the node element's next siblings over its rect (a `role="button"` row's children are presentational), none while disabled ([behaviors.rs](../crates/web/src/semantics/behaviors.rs); Flutter's web engine shows none) | browse to the button, activate it |
| Windows | — UIA has no custom actions | the app's context menu (Shift+F10) |

## Tests

Custom actions: the `custom_actions*` rows (macOS only built); the widgets demo's `CustomAction` check rows
([widgets-checks.md](widgets-checks.md)). Runs by ear under VoiceOver, Orca and TalkBack were
dropped by the owner (2026-12-09).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
