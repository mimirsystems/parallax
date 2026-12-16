# Android accessibility checks

How [Android accessibility](android-a11y.md) is checked on the emulator, what TalkBack does on `examples/hello` today,
and the tables it is matched against. Flutter's `AccessibilityBridgeTest` rows: [android-a11y-oracle.md](android-a11y-oracle.md). Host tests:
[a11y/tests.rs](../crates/android/src/a11y/tests.rs), [a11y/oracle.rs](../crates/android/src/a11y/oracle.rs)
(`cargo test -p parallax-android a11y`).

## Emulator

TalkBack ships only in Google Play system images: AVD `parallax_talkback_35` (`system-images;android-35;google_apis_playstore;x86_64`,
Pixel 7). Start it headless (`-no-window`), then `cargo parallax run android`. With the app running,
[`scripts/android-a11y.sh`](../scripts/android-a11y.sh) (adb helpers shared with android-smoke.sh:
[adb-helpers.sh](../scripts/adb-helpers.sh)):

- `talkback on|off`: TalkBack through `settings put secure enabled_accessibility_services` (grants its notification
  permission first, whose prompt would cover the app).
- `dump [table]`: the app's nodes as uiautomator sees them, one row each: class, content description, text, set flags,
  tab-separated. With a table file (rows in the same format, `#` comments) it diffs. uiautomator is itself an
  accessibility client that connects, reads and disconnects: without TalkBack each dump activates the tree and drops
  it after; GPUI's tree is whole at activation, its grafted trees follow a frame later (below).
- `activate <label> <log line>`: holds a finger on the node (the emulator console's touchscreen, `adb emu event
  mouse`: TalkBack's touch explorer ignores `adb shell input`), then double taps, and waits for the app's log line.
  It proves hover routing, accessibility focus and `ACTION_CLICK` reaching GPUI.

Never run `uiautomator events` alongside TalkBack: a UiAutomation connection suspends every accessibility service, and
only one may exist (a second `uiautomator` fails). Logcat shows GPUI's `Accessibility activated` / `deactivated` and
any `parallax: accessibility: …` JNI failure.

## The tables (2026-11-28, wave-17)

Tables in [scripts/a11y-expected/android/](../scripts/a11y-expected/android/), each matched on `parallax_talkback_35`
with TalkBack on (`APP` names the app's package):

| Table | How to reach it |
|---|---|
| `hello.tsv` | hello as it starts: its three `EditText`s (the password one `password`; their labels are hints, which uiautomator does not dump) and the **Accessibility** button |
| `hello-a11y.tsv` | `activate Accessibility "hello: accessibility screen"`: every control of [examples-a11y.md](examples-a11y.md) in a scrollable `ListView`, the `Rows` list with the rows on screen |
| `native-view-graft.tsv` | examples/native-view started with `--ez graft true` (`APP=io.github.xuckless.parallax.nativeview`): the surface's grafted page, then the WebView in its placeholder's place with its own page |

On the graft demo `activate "Sign in" "native-view: page: sign in"` reaches the grafted button (the next dump reads
"Signed in"), and `activate "Tap me" "page: tapped"` the WebView's own button, through the hover a stitched View
takes. What a dump cannot show (heading, collection, hint, expanded state) the host rows check and TalkBack reads.

In CI (`gate5-android`, which runs android-smoke.sh): the `google_apis` image has no TalkBack, so its last two steps open hello's Accessibility screen
(a tap at the node uiautomator finds) and match `hello-a11y.tsv` with no screen reader on
([android-smoke.sh](../scripts/android-smoke.sh)). Each uiautomator dump connects, reads and leaves before GPUI's next
frame; GPUI's activation answers with the whole tree, drawn on the spot ([patch 0094](../patches/0094-a11y-activation-whole-tree.patch)),
so the dump reads every node (before it, only the root). A grafted tree still comes with the next frame, so
`native-view-graft.tsv` needs TalkBack on.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
