# OS dialogs: file-type filters and the iOS fills

GPUI's own dialog hooks (`App::prompt_for_paths`, `prompt_for_new_path`, `Window::prompt`, `App::set_menus`), with
the fork patches that add file-type filters and fill iOS's stubs. Everything here is additive: the old methods keep
their signatures and behaviour. Apps reach it as `parallax::gpui`; the system plugin builds on it.

## File-type filters (patch [0128](../patches/0128-path-prompt-filters.patch), backends 0130, 0140–0142)

```rust
let images = PathFilter::new("Images").extensions(["png", "jpg"]).mime(["image/*"]);
let paths = cx.prompt_for_paths_filtered(options, vec![images.clone()]);
let path = cx.prompt_for_new_path_filtered(&dir, Some("photo.png"), vec![images]);
```

No filters is every file. `PathFilter` is `#[non_exhaustive]`: build it with `new` and the builders.
`PathPromptOptions` stays as upstream has it (a field there would break 0.4's API). Several filters:

| Platform | What the filters become | Several filters |
|---|---|---|
| macOS ([0140](../patches/0140-macos-path-prompt-filters.patch)) | NSOpenPanel / NSSavePanel `allowedContentTypes`: each extension and MIME type as a UTType | one list: any filter matches |
| iOS ([0130](../patches/0130-ios-document-picker.patch)) | the document picker's content types, the same UTTypes | one list: any filter matches |
| Windows ([0141](../patches/0141-windows-path-prompt-filters.patch)) | IFileDialog `SetFileTypes` (globs per filter, the first extension the default); MIME-only filters are left out, and none left is "All files" | a dropdown, one filter at a time: "All supported files" (their union) first and preselected, then each filter |
| Linux ([0142](../patches/0142-linux-path-prompt-filters.patch)) | the FileChooser portal's `filters` (globs, case-insensitive as `*.[pP][nN][gG]`, and MIME types per filter), open and save | the same dropdown: the union first, then each filter |
| Android | the storage access framework's MIME types: `mime`, then `extensions` through `MimeTypeMap` ([android-dialogs.md](android-dialogs.md)) | one list: any filter matches |
| Test platform | recorded: `TestAppContext::path_prompt_filters()` | as given |
| Others | `Platform::prompt_for_paths_filtered`'s default: the unfiltered prompt | every file |

The union is `PathFilter::with_all_supported`, so `pick_images(Both)` opens on images and videos everywhere. The
UTTypes come from gpui_platform_apple's `path_filter_types.rs` (in 0128, as 0130 applies before 0140): extensions, then MIME
types, with expo-document-picker's wildcard table ("image/*" → `public.image`, "*/*" → `public.item`, …). A type
UniformTypeIdentifiers doesn't know is dropped, as Expo drops it; when none is left the list is `public.item`, since
an empty one greys out every file in iOS's picker.

To add a platform: override the two `_filtered` methods in its `Platform` and make the unfiltered ones call them
with no filters, as macOS, Windows and Linux do.

## iOS alert (patch [0129](../patches/0129-ios-alert-prompt.patch))

`window.prompt(level, msg, detail, answers, cx)` presents a `UIAlertController` from its own window above the app's
(React Native's RCTAlertController):
`msg` the title, `detail` the message, answers as actions in order; the tapped one's index is the answer. The cancel
answer gets the cancel style (only the first: UIKit allows one), the first other answer is `preferredAction`, no
answers is one "OK" (React Native's RCTAlertManager rules). The level isn't shown (iOS 17 has no severity). The alert
window is freed after a tap, or when its scene disconnects with the alert still up.

## iOS document picker (patch [0130](../patches/0130-ios-document-picker.patch))

| Call | Picker | Answer |
|---|---|---|
| `prompt_for_paths(_filtered)`, files | `forOpeningContentTypes:asCopy:YES`, the filters' UTTypes, any item without | the app's own copies (tmp inbox) |
| same, directories only | `public.folder`, in place | the folder, security-scoped |
| `prompt_for_new_path(_filtered)` | exports an empty file named after the suggestion (`asCopy:YES`) | where the user put it, security-scoped: write it there |

Cancel or a swipe down answers `Ok(None)`; a call while a picker is up answers an error. The picker goes over the
topmost presented controller that is not being dismissed. iOS exports an existing file, so save filters don't
apply. Security-scoped access lasts until the app exits (GPUI's answer is a path, with no later point to stop it).

## iPad menu bar (patch [0131](../patches/0131-ios-menu-builder.patch))

`cx.set_menus(menus)` keeps the menus (`cx.get_menus()` returns them) and rebuilds UIKit's main menu, which the app
delegate fills in `buildMenuWithBuilder:`. The first menu's items join the application menu; "Edit" joins UIKit's
Edit menu, keeping its cut, copy, paste and select all for text fields; "File", "View", "Window" and "Help" replace
the system menu of that title (keeping its identifier); others go before Window. Items whose `os_action` is Cut,
Copy, Paste or Select All are left to UIKit's own (same selectors as macOS sends); an own Undo or Redo removes
UIKit's. Separators make inline groups, checked and disabled (or in a disabled menu) carry over. An action's binding,
chosen as macOS chooses its key equivalent, is its key command (also in the hold-⌘ overlay) only when it is one
keystroke with ⌘ or ⌃: UIKit matches key commands before the focused view, so a plain key would be lost while typing.
A chosen item reaches `cx.on_app_menu_action`; one chosen from menus `set_menus` replaced before UIKit rebuilt does
nothing. `on_validate_app_menu_command` isn't wired.

## Tests

Table rows in the fork, run by [patch-test.sh](../scripts/patch-test.sh) ([patch-tests.md](patch-tests.md)):
`path_filter_builds_and_globs`, `dropdowns_get_all_supported_first`, `test_path_prompt_filters_reach_the_platform`
(through the test platform), `filters_become_type_queries` (gpui_platform_apple, `apple-pure`), `filters_become_portal_filters`
(gpui_platform_linux); gpui_platform_ios's `answers_become_alert_actions`, `options_become_open_requests`,
`suggested_names_become_export_sources`, `menus_become_the_menu_bar`, `keys_become_key_inputs`,
`bindings_become_shortcuts` and `menu_tags_find_their_actions` (`ios-pure`). The UIKit side is checked on the iOS
simulator (alert answer, open and save, the iPad menu bar).

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
