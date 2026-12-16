# Widget accessibility properties per platform

What each platform's screen reader gets from the properties the widgets set
([widgets-a11y-props.md](widgets-a11y-props.md)).

"—": the platform has no such property; the widget's label, `aria_description` (read as a hint) or role carries it.

| Property | macOS (VoiceOver) | Windows (UIA) | Linux (AT-SPI) | Android (TalkBack) | iOS (VoiceOver) | Web (ARIA) |
|---|---|---|---|---|---|---|
| has popup | AXHasPopup, AXPopupValue (AK 0019) | AriaProperties haspopup | HasPopup + "haspopup" (AK 0017) | `setCanOpenPopup` | — | `aria-haspopup` |
| autocomplete | AXAutocompleteValue (AK 0019) | AriaProperties autocomplete (AK 0018) | SupportsAutocompletion + "autocomplete" (AK 0017) | — | — | `aria-autocomplete` |
| invalid | AXInvalid (AK 0019) | IsDataValidForForm false (AK 0018) | InvalidEntry (AK 0017) | `setContentInvalid` | — (description) | `aria-invalid` |
| required | AXRequired | IsRequiredForForm | Required | `setFieldRequired`, API 36+ | — | `aria-required` |
| controls | AXLinkedUIElements | ControllerFor | ControllerFor | — | — | `aria-controls` |
| active descendant | focus (consumer) | focus (consumer) | focus (consumer) | accessibility focus (consumer) | VoiceOver focus (consumer) | `aria-activedescendant` (on the IME mirror for a field) |
| busy | AXElementBusy (AK 0019) | AriaProperties busy | Busy (AK 0017) | — | — | `aria-busy` |
| modal | isAccessibilityModal + 0110 | IsModal + 0110 | Modal + 0110 | 0110 | 0110 | `aria-modal` on every dialog (Flutter) + 0110 |
| hidden | dropped | dropped | dropped | dropped | dropped | `aria-hidden` on the subtree |

"AK 00NN": [AccessKit fork patches](accesskit-fork-crates.md); "consumer": `accesskit_consumer` reports the
descendant as focused. Android, iOS and web code: [crates/android](../crates/android/src/a11y/node.rs),
[crates/web](../crates/web/src/semantics/roles.rs) (`ARIA_STATES`). Can't express: has popup, autocomplete, busy
and controls on iOS (UIAccessibility has no such trait); autocomplete, busy and controls on Android; required on
Android below API 36; `aria-modal` on a web node that is not a dialog. iOS has no tab-bar trait on tab lists yet.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
