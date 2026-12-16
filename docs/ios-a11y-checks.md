# iOS accessibility checks: idb dumps, Dynamic Type, VoiceOver

## hello's tree through idb

[ios-a11y-checks.sh](../scripts/ios-a11y-checks.sh) runs hello on a simulator ([run-check.sh](../scripts/run-check.sh)
`--detach`), taps **Accessibility**, reads the elements UIKit gives VoiceOver with `idb ui describe-all` and compares
them with [expected.json](../examples/hello/a11y/expected.json) through
[ios-a11y-compare.py](../scripts/ios-a11y-compare.py): each node's element type, label and value, by its
`accessibilityIdentifier` (AccessKit's `author_id`, hello's ids). Then it taps Add one, the check box and the switch
and compares the `actions` rows' `expect` rows. On macOS:

```sh
scripts/ios-a11y-checks.sh ["iPhone 17 Pro"]   # default: the first available iPhone
```

It needs `cargo parallax`, the `idb` client (`pip install fb-idb`) and `idb_companion`
(`brew install facebook/fb/idb-companion`); `IDB` and `IDB_COMPANION_BIN` name them off `PATH`. Output (hello's log,
every dump) lands in `target/ios-a11y-checks/`. CI's `gate5 ios` job runs it after hello's run check.

- **Role table.** `ROLE_TYPE` in the compare script maps AccessKit's roles to idb's types. iOS has no switch or
  status type: a switch reads as a toggle button (`CheckBox`, as `UISwitch`), a status as a plain element, a list row
  (a labelled leaf) as static text. A new role in expected.json needs a row there.
- **Containers are walked, not listed.** idb leaves out the scroll view (VoiceOver walks into it) and lists the list
  as one group without its rows, so the rows are read with `describe-point` down the list's frame and checked in
  order against the list's children (only those on screen).
- **Taps, not VoiceOver actions.** idb drives touches; the values read afterwards are VoiceOver's. VoiceOver's own
  actions (activate, increment, the rotor) are the owner's check.
- **Reads are retried.** Right after launch the simulator's accessibility service can miss idb's frontmost request
  or answer with the bare application, and on a slow CI runner a tap can reach the app a minute late, so each dump is
  read again (every 2 s, up to 90 s) until the node it waits for shows (the screen's Back button after tapping
  Accessibility) and, after each tap, until the expected values show.

Last run (2026-11-28, iPhone 17 Pro, iOS 26.5): every node, the rows on screen and the three taps match.

## Dynamic Type

[Patch 0083](../patches/0083-ios-text-scale.patch) logs `text scale factor <f> (Dynamic Type)` when the content size
category changes. On a simulator with hello running:

```sh
xcrun simctl ui booted content_size accessibility-extra-large   # logs 2.3529413 (40 / 17)
xcrun simctl ui booted content_size large                       # logs 1
```

## VoiceOver

The simulator has no VoiceOver; Xcode's Accessibility Inspector reads the same elements idb does. Speech, gestures,
the rotor and Braille are the owner's checks on the iPad, with a device build signed as in [cli-ios.md](cli-ios.md); the
steps are prepared fresh on the owner's Mac when a change needs them.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
