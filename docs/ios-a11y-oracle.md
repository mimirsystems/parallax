# iOS accessibility: Flutter oracle rows

Flutter 3.50.1's iOS accessibility tests ([SemanticsObjectTest.mm](https://github.com/flutter/flutter/blob/3.50.1/engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObjectTest.mm),
[accessibility_bridge_test.mm](https://github.com/flutter/flutter/blob/3.50.1/engine/src/flutter/shell/platform/darwin/ios/framework/Source/accessibility_bridge_test.mm))
are rows of [flutter_oracle.rs](../crates/ios/tests/integration/flutter_oracle.rs), one per Flutter test and named
after it (AGENTS.md porting rule 6). Each builds the AccessKit tree for Flutter's semantics nodes, asks UIKit's
accessibility methods and checks what Flutter checks. They run on the simulator with parallax-ios's other tests
([ios-a11y.md](ios-a11y.md#tests)): 35 rows, all passing.

## Ported (35 rows)

| Group | Flutter tests |
|---|---|
| Hit testing | `testAccessibilityHitTestFocusAtLeaf`, `…NoFocusableItem`, `…OutOfRect`, `testAccessibilityHitTestSearchCanReturnPlatformView` |
| Show on screen | `testAccessibilityScrollToVisible`, `…WithChild`, `testShouldDispatchShowOnScreenActionForHeader`, `testAccessibilityObjectDidBecomeFocused` |
| Traits | `testPlainSemanticsObjectWithLabelHasStaticTextTrait`, `…WithHeadingLevelHasHeaderTrait`, `testIntresetingSemanticsObjectWithLabelHasStaticTextTrait` (and `1`, `2`) |
| Identity, locale | `testFlutterSemanticsObjectHasIdentifier`, `…HasLocale`, `…LocaleNil` |
| Toggles, slider | `testFlutterSwitchSemanticsObjectMatchesUISwitch`, `…Disabled`, `testFlutterSemanticsObjectOfRadioButton`, `testRadioButtonIsNotSwitchButton`, `testSliderSemanticsObject` |
| Containers | `testSemanticsObjectContainerAccessibilityFrameCoversEntireScreen`, `testRootSemanticsObjectContainerAccessibilityContainerIsBridgeView`, `testChildSemanticsObjectContainerAccessibilityContainerIsParentContainer`, `testUpdateSemanticsEmpty`, `testUpdateSemanticsOneNode`, `testScrollableSemanticsContainerReturnsCorrectChildren` |
| Lifetime | `testSemanticsObjectDeallocated`, `testFlutterSemanticsObjectReturnsNilContainerWhenBridgeIsNotAlive`, `testUIFocusSystemMethodsDoNotCrashWhenBridgeIsDead`, `testSemanticsObjectAndContainerAccessAfterBridgeDestruction` |
| Native views | `testFlutterPlatformViewSemanticsContainer` (the view stands at its placeholder, in order, and is not kept alive) |
| Text fields | `testTextInputSemanticsObject`, `…_canPerformAction`, `…_editActions` (the focused field's surrogate is a recording view set as the text input view; Flutter mocks `textInputSurrogate`) |

Translations: Flutter's hit-test order lists the topmost child first; AccessKit's children are in paint order, last
on top, so the rows list the same picture reversed. AccessKit leaves out `GenericContainer` nodes, so Flutter's plain
node is a `Group`, and a `Label` node's text is its value. A real `UISwitch` answers 0 and nil in a test binary with
no accessibility runtime loaded, so the switch rows state what it gives VoiceOver on iOS 17+ (toggle button, "1"/"0",
not enabled); hello's switch shows the same through idb ([ios-a11y-checks.md](ios-a11y-checks.md)).

## The four differences, decided

| Case | AccessKit did | Decision |
|---|---|---|
| Hit-test order | topmost (last) child | Keep: it is Flutter's rule in paint order; the rows pin it |
| Unlabelled leaf, or nothing under the point | the element anyway, or the window | Flutter: a miss returns nil; VoiceOver focusing a blank element (or the whole window) reads nothing useful |
| Toggled radio button | toggle-button trait, value "1"/"0" (VoiceOver: "switch button") | Flutter: a button, no value; Parallax adds the selected trait when checked, UIKit's own convention for one-of-many options |
| Slider activation | false, so UIKit taps its centre and the value jumps to the middle | Flutter: swallow it (true, no action) |
| A node with a value or actions, or a labelled non-container (a toast), with a child to act on | a leaf hiding the child, or a container nobody reads | Flutter's `SemanticsObjectContainer`: the node's element beside its children ([container.rs](../crates/ios/src/container.rs)) |

Also from Flutter: a labelled leaf with no other trait (not a text field) reads as static text. Parallax's own rows
(no Flutter test) are named `parallax: …`: an unfocused password field's surrogate, a select beside its Clear button, and custom actions (accessibility_bridge.mm's
`FlutterCustomAccessibilityAction`, [custom_action.rs](../crates/ios/src/custom_action.rs)).

## Not ported

- Need a hook on posted notifications (`QueuedEvents` raises them straight to UIKit): `testShouldTriggerAnnouncement`,
  the layout-change rows (`testLayoutChange*`, `testAnnouncesLayoutChange*`), `testAnnouncesScrollChange*`.
- No AccessKit match: `testShouldDispatchShowOnScreenActionForHidden` (a hidden node is never an element),
  `…UseDefaultLocale`, `…PrioritizedSectionLocale` (no app locale), tooltip and attributed-string rows,
  `accessibilityRespondsToUserInteraction` rows, `testIsVoiceOverRunning`.
- Dropped as before: Flutter's object graph (`testCreate`, `testSetChildren`, …), its `UIScrollView` stand-ins
  (`*FlutterScrollableSemanticsObject*`, implicit scroll, scroll extents), `UIFocusSystem` items, routes, modal
  ignores, view-controller rebinding, hot restart, channels.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
