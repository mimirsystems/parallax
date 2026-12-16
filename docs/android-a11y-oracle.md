# Android accessibility: Flutter's oracle rows

Flutter's `AccessibilityBridgeTest` (3.50.1, [ledger](../third_party/flutter/PORTED.md)) as rows for
[Android accessibility](android-a11y.md); the emulator checks are in [android-a11y-checks.md](android-a11y-checks.md).

[a11y/oracle.rs](../crates/android/src/a11y/oracle.rs) runs them on the host against the ported adapter, one named row
each: Flutter's semantics node becomes the AccessKit node GPUI sends, and the row checks the adapter's decision (the
node info's values, the queued events, GPUI's requests). Copying a decision into the Java node info is JNI, which the
emulator's dump checks. AccessKit's behaviour is the expected one where it differs from Flutter's, noted in the row.

- **Host rows:** `itDescribesNonTextFieldsWithAContentDescription`, `itIgnoresUnfocusableNodeDuringHitTest`,
  `itHoverOverOutOfBoundsDoesNotCrash`, `itDoesNotCrashWhenHitTestingChildWithUninitializedTransform`,
  `itPerformsClearAccessibilityFocusCorrectly`, `itSetsFocusabilityBasedOnFlagsCorrectly` (AccessKit: focusable means
  GPUI's focus action), `itSetsFocusedNodeBeforeSendingEvent`, `itClearsFocusedNodeBeforeSendingEvent`,
  `sendFocusAccessibilityEvent`, `itSetsCheckedStateBasedOnFlagsCorrectly` (mixed reads checked before API 36), the
  class-name rows (`itAddsScrollViewToClassName`: AccessKit's `ListView`; `ProgressBar`, `ComboBox`, `MenuItem`,
  `MenuItemCheckbox`, `MenuItemRadio`, `ListView`, `RadioGroup`; `Menu` and the popup flag from Flutter, below), `itAddsRangeInfoToProgressBar`,
  `itAddsRangeInfoToSlider_withPercentage` (numbers, not strings), `itAddsActionSetProgressForSlider`,
  `itOmitsActionSetProgressForProgressBar`, `itCreatesURLSpanForlinkURL` (AccessKit: the `targetUrl` extra).
- **Text runs** (GPUI's fields send one `TextRun` per line, `text_field_a11y`): `itCanPredictSetSelection`,
  `itCanPredictCursorMovementsWithGranularityCharacter`, `…Line` (AccessKit moves by Android's text segments: the caret
  ends at the far end of the line it reads), `itAlsoFireSelectionEventWhenPredictCursorMovements`,
  `itDoesNotFireSelectionEventWhenPredictCursorMovementsDoesNotChangeSelection`. Not yet: `…WithGranularityWord` and
  `…WordUnicode`: the runs carry no `word_starts`, so word steps have no words to stop at.
- **Native views:** `itProducesPlatformViewNodeForHybridComposition`, `itMakesPlatformViewImportantForAccessibility`,
  `itMakesPlatformViewNoImportantForAccessibility`, `itUnfocusesPlatformViewWhenPlatformViewGoesAway` (Android clears
  the focus inside a View made `NO_HIDE_DESCENDANTS`), `itIgnoresPlatformViewsDuringHoverIfRequested` (GPUI's view is
  always the overlay), `itFindsPlatformViewsDuringHoverByDefault` (a placeholder without a View),
  `itDoesNotCrashWhenEmbeddedViewIsNull`; and a grafted tree's hover and click.
- **Emulator only (JNI):** `itTakesGlobalCoordinatesOfFlutterViewIntoAccount` (bounds plus the view's screen position:
  `activate` lands on the node), `SetSourceAndPackageNameForAccessibilityEvent` (event.rs sets both on every event).
- **Differs by design:** `itAddsClickActionToSliderNodeInfo` (AccessKit #807 omits it: TalkBack's double tap then sets
  the middle).
- **Filled from Flutter** (AccessKit sets none of it; ported from `BaseRoleConfigurator` and its role configurators,
  one commit each, listed in [a11y/node.rs](../crates/android/src/a11y/node.rs)'s header): `itAddsMenuToClassName`
  and the popup flag, `itAddsRangeInfoToProgressBar_missingMinAndMaxValue`, the
  `clickable` flag with the click action (`configureTappable`), `itSetsHeadingWhenHeadingLevelIsPositive`,
  `itDescribesTextFieldsWithTextAndHint` (a field's label is its hint, as an `EditText`'s), `itAddsCollectionInfoAPI32/33`
  and `itAddsCollectionItemInfoAPI32/33` (from GPUI's set size and positions; Flutter's rule for nested scroll views,
  which keys off the accessibility focus, is not ported), `itSetsExpandedStateBasedOnFlagsCorrectly` and expand / collapse
  (from API 36, as Flutter: the emulator's API 35 shows none), `itCanPerformSetText` (predicted, as Flutter; a password's prediction is masked),
  `itSetsIdentifierCorrectly` (the author id is the resource id uiautomator finds a node by).
- **Passwords:** the adapter keeps no masker: GPUI masks every tree, grafts included, before it arrives
  (`a_grafted_password_reaches_the_adapter_masked` drives GPUI's test platform into the adapter end to end).
- **Gaps (AccessKit sets none of it):** `itSetsNodeImportantForAccessibility*`, `itSetsTraversalAfter`,
  `itSetsTooltipCorrectly`, the API 36 checked/expanded content changes.
- **Not applicable:** channels, routes and announcements, locale spans, OS flags (bold text, invert colours, high
  contrast, animations: [os-settings.md](os-settings.md)), release.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
