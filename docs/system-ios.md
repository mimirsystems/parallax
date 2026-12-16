# System UI on iOS

How [parallax-system](system.md) shows the OS's own UI on iPhone and iPad. Its iOS code is Swift, Objective-C
and Objective-C++ in [plugins/system/ios](../plugins/system/ios/), declared in the crate's
`[package.metadata.parallax.ios]` ([plugins.md](plugins.md)) and linked by `cargo parallax`; a plain `cargo build`
for iOS does not link. Rust ([ios.rs](../plugins/system/src/ios.rs)) calls each presenter with GPUI's `UIView`
and the presentation's token ([pending.rs](../plugins/system/src/pending.rs)); each answers once through a
`parallax_system_answer_*` function ([ParallaxSystem.h](../plugins/system/ios/ParallaxSystem.h)).

| Item | UIKit | Source (ported as it is, ledgers in third_party/) |
|---|---|---|
| `alert`, `window.prompt` | `UIAlertController` alert | fork patch 0129 (React Native `RCTAlertManager.mm`) |
| `action_sheet` | `UIAlertController` action sheet | React Native `RCTActionSheetManager.mm` |
| `popup_menu` | UIKit's context menu at the point: react-native-menu's button there, opened with `performPrimaryAction()` (iOS 17.4; before, `UIEditMenuInteraction`) | react-native-menu `MenuViewImplementation.swift`, `RCTMenuItem.swift` (rows), glue `ParallaxMenu.swift` |
| `.native_context_menu` | one `UIContextMenuInteraction` on GPUI's view (patch 0135): UIKit's long press or secondary click over the element's region (GPUI's hit test, src/ios.rs) opens its menu, the region lifted as the preview | react-native-menu `MenuViewImplementation.swift` (`configurationForMenuAtLocation`), glue |
| `pick_date` | `UIDatePicker` (calendar for dates, wheels for times) in a half-height sheet | datetimepicker `RNDateTimePicker.m` |
| `share` | `UIActivityViewController` (text, link, files) | `RCTActionSheetManager.mm`, expo-sharing's file rule |
| `pick_images` | `PHPickerViewController`, picks copied to `tmp/parallax-picked/` | react-native-image-picker `ImagePickerManager.mm` |
| `pick_colour` | `UIColorPickerViewController`: closed (its button, a swipe, a tap outside) it answers the colour chosen, `None` when none was (the web input's rule) | glue (`ParallaxColourPicker.m`) |
| `pick_files`, `save_file`, menu bar | document picker, iPad menu bar | fork patches 0130, 0131 |

**Presenting** ([ParallaxPresent.m](../plugins/system/ios/ParallaxPresent.m), React Native's
`RCTPresentedViewController`): from the GPUI window's root controller, then whatever it presents. On an iPad every
controller is a popover pointing at the call's `anchor` (centred with no arrow without one: colour and photos take
none); on a phone each keeps its own style. A dismissal the controller does not report itself (a swipe down, a tap
outside a popover) answers as a cancel. Every answer waits for its dismissal to end (`ParallaxAfterDismissal`), so the
app may present the next item at once; a presentation UIKit would refuse (one is still presenting or dismissing, asked before presenting: a remote
controller such as the colour picker has no presenting controller until its service answers) answers `Os`. A share
that UIKit closes after a backed-out activity, with no later call, answers `Dismissed`. Dates are Gregorian in the
local time zone whatever the person's calendar. The menu bar route is `Native` only on an iPad (`MenuBar` probe): GPUI's
first menu joins the app menu (macOS's rule), the others replace or join UIKit's (patch 0131).

**Differences from the other targets**, by UIKit's design:

| What | Why |
|---|---|
| Before iOS 17.4 a popup menu draws no check marks | `UIEditMenuInteraction` was UIKit's only menu at a point from code |
| The edge swipe back is an owner check | idb's synthetic touches never start UIKit's screen-edge recognizer; patch 0135 keeps it GPUI's (its delegate is the view) |
| An iPad action sheet hides its cancel action; a tap outside chooses it | UIKit's popover rule |

## Checks

Rows with `"backends": ["idb"]` in the [check table](../plugins/system/example/checks/expected.json) run with
`scripts/widgets-checks.sh --app system --device <simulator> ios` ([system-checks.md](system-checks.md)).
The share sheet, colour picker and photo picker are remote views that idb's dump does not show; they are
checked by hand, the photo pick after `xcrun simctl addmedia <udid> <image>`.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
