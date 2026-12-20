# Changelog

All notable changes to the published crates (`parallax`, `parallax-platform`, `parallax-android`, `parallax-ios`, `parallax-motion`,
`parallax-web`, `parallax-ext`, `parallax-widgets`, `cargo-parallax`, from 0.4.1 the plugin `parallax-native-ui`, from 0.6.0 the plugin `parallax-presets`, from 0.6.1 the plugin `parallax-3d`, from 0.8.0 the plugin `parallax-style`, from 0.7.0 `parallax-icons`, and from 0.9.0 `parallax-inlay`, the `parallax-inlay-*` plugins and `parallax-inlay-code-generator`; from 0.9.0 `parallax-native-ui` is `parallax-system` and `parallax-presets` is `parallax-looks`). Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[SemVer](https://semver.org/) (pre-1.0: a minor bump may break; from 0.4.0 only a new 0.N line breaks). Release lines and the API rule:
[api-stability.md](docs/api-stability.md).

## [Unreleased]

### Changed

- GPUI is [zed-industries/gpui](https://github.com/zed-industries/gpui) `b3503fc` (2026-12-19, was `dbda355`). An
  app that uses these APIs changes with it: `capture_screenshot` and `render_scene_to_image` return `BgraImage`
  (straight-alpha BGRA, was `RgbaImage`); `Menu` owns its items (`OwnedMenu` and `OwnedMenuItem` are deprecated
  aliases, `Menu::owned` does nothing); `ImageFormat`'s values are upper case (`PNG`, `SVG`, `PNM`); scroll offsets
  are `PrecisePixels`; `set_client_corner_radii` exists on Wayland only.

### Fixed

- `parallax-style`: a `layout_id` / `morph_layout` morph at fractional positions (scale 1.25) no longer stays stuck at an old size: the painted size is compared to the layout's within 0.01 px. A window resize jumps the morphs to their new layout instead of trailing it (Framer's `updateBlockedByResize`).
- `parallax-style`: nested layout ids no longer move twice: a morph inside another works in the outer morph's space.
- `cargo parallax shot`: `scripts/build-weston.sh` names each missing build dependency with its Fedora and Debian package (it said only "run build-weston.sh"); a fractional `[shot] scale` or `--scale` is refused with a message that Weston's scale is an integer, and docs/cli-shot.md says shots use the pixman renderer, so materials show their Solid tier.
- `parallax-widgets`: `MaterialExt` (`.material(Material)`) is public, so an app's own surface wears a theme solid or glass.
- `parallax-widgets`: the Scaffold's title bar zooms the window only on a double click on the bar itself, not on a `title_bar_child` control; `ScaffoldTokens::title_bar_border_width` (1; 0 turns the line under it off).
- `parallax-widgets`: a `DropdownMenu`'s rows take their trigger's control size, and `MenuBuilder::row_size` picks another; `size.min_touch_target` holds only while the last input is a touch.
- `parallax-system`: `NativeContextMenu` implements `Styled` (on its wrapper), so `.flex_1()` or `.size_full()` reaches the element.
- `parallax-icons`: `IconSet::with_grid` puts an app's own icons on a grid other than 24 (`paint_paths_on_grid`, `parse_svg_on_grid`).
- A `HeadlessAppContext` window on a real renderer (the widget harness's twin, an app's snapshots) reports its GPU's
  tier, so it draws glass and custom materials; it drew everything at the Solid tier.

### Known issues

- A paint animation (spinner, skeleton, endless progress) renders its view every frame again, as before 0.10: GPUI
  `b3503fc` keeps no paint to replay at a present ([upstream-notes-2.md](docs/upstream-notes-2.md)).

## [0.10.1] - 2026-12-16

A hardening pass after 0.10.0: leaks, hangs, panics and wrong answers found by a read of every plugin and essential,
and fixed without breaking 0.10 code. The fork crates move to revision 3 (patch 0153's test explains its `unsafe`).

### Added

- `parallax-inlay`: `NativeObject::downgrade` and `WeakNativeObject`, for a listener of an object's own events: a clone
  captured there kept the object, and its OS object, for good ([inlay.md](docs/inlay.md)).
- `parallax-location`: `failed_event_text` and `failed_event_parts`, the one place the typed failed event (the error's
  native name, then its words) is written and read back.
- `parallax-system`: `MINUTE_INTERVALS`, the minute intervals `pick_date` accepts.

### Fixed

- `parallax-live-activities` on Android: a new activity's id starts past every activity still on screen, read at each
  start; a list the OS could not give fails the start, where `init` ignored it and ids restarted at 1 over old ones.
- Android: `parallax-app-icon`, `parallax-background-location`, `parallax-background-tasks`,
  `parallax-biometric-unlock`, `parallax-in-app-purchases`, `parallax-location`, `parallax-long-running-tasks`,
  `parallax-notifications`, `parallax-permissions`, `parallax-print`, `parallax-push-notifications`,
  `parallax-screen-control` and `parallax-store-review` no longer leak a call's answer when the class or its arguments
  fail to load (the call already failed; the answer's few bytes stayed behind).
- `parallax-passkeys` (Android): a request whose Kotlin object fails to be made no longer leaks its answer.
- `parallax-device-account-sign-in` (Android): a sign-in whose Kotlin object or options fail to be made no longer
  leaks its answer.
- `parallax-system`: `pick_date` refuses a `minute_interval` outside `MINUTE_INTERVALS` (1 to 30, dividing 60) and
  `pick_images` a `limit` of `Some(0)` with `Error::Invalid`, where each platform read them its own way.
- `parallax-system` on Windows frees the menu and its submenus when building a popup or menu bar fails midway.
- `parallax-system`'s fallback alert answers `window.prompt` when its dialog fails to open or closes with no button
  (the cancel button's index, else the last's), where the prompt waited forever.
- Android: a dispatcher whose setup fails after registering with the Looper (a thread that cannot spawn) unregisters
  and closes its wake fd; a failed wake of the main thread is logged, a full counter (a wake already pending) is not.
- `parallax-android`: a native view's placement is committed only once Java has taken it, so a call that failed with a
  transient exception is tried again on the next frame (the views stayed misplaced until something moved); the
  accessibility placeholders follow the new tree and keep the old ones only for a change Java refused.
- `parallax-ios` and `parallax-web`: a kind, id or JSON text holding a NUL is an error (iOS wrote under the text cut
  at the NUL, Android kept it whole, and the caller was told it worked); the web picker's error says the input
  reported an error, where it always said `error`.
- `parallax-web`: a live region stranded in a modal dialog that was removed before the clear timer goes back to the
  host, where later announcements set text nobody could read.
- `parallax-inlay` on Android: a batch that throws in Kotlin no longer leaks the views and glass pictures it destroyed
  before it threw; Rust asks Kotlin which inlays are still alive and lets go of the rest.
- `parallax-inlay`: warming cut short because its window went away is tried again by the next `warm()`, where it
  ended warming for that window and kind; a kind the OS refuses is not retried, and views already pooled are kept.
- `parallax-inlay-code-generator`: a record field holding a native object is a spec error (it generated Rust that did
  not compile); a `prop` entry's real error is shown (`{ bool = true, color = "red" }` was read as a bool); a command
  named `send_<event>_event` for an existing event and an infinite or NaN `android_corner_radius` are refused.
- `parallax-inlay-web-view` (Linux): showing a screen again takes the page back from a later view, where `Show` for a
  known screen did nothing.
- `parallax-inlay-web-view` (Windows): a discarded page (restart, give-up, replacement, failed open) is closed, where
  only its references were released and the WebView2 controller and its browser process leaked.
- `parallax-inlay-camera` (Windows): previews are a stack per camera, so the one beneath resumes when the top is
  destroyed or switched away; it kept its last frame for good.
- `parallax-inlay-map` (Linux): a recreated session starts with nothing drawn, so a first-frame failure is reported
  as a view failure, not a lost GPU.
- `parallax-inlay-video`: a time update that is late waits zero and fires at once, where it panicked and ended the video
  thread without `PlaybackFailed`.
- `parallax-inlay` (Linux): a GStreamer missing-plugin message without a detail, caps or structure name is ignored,
  where it read a null pointer.
- `cargo parallax run|build ios|macos` check their Rust targets before the long build, with the `rustup target add`
  that fixes it; `doctor` checks every target this host builds (Android's 32-bit ABIs, macOS, Intel simulators
  included), from one table ([cli-doctor.md](docs/cli-doctor.md)).
- `cargo parallax`: `[[controls]]` `android_icon` is a checked drawable name and escaped into the manifest (a quote
  in it injected manifest XML); `app.name` gets one file-name check for the macOS bundle and the MSIX (empty, leading
  dot, slash, colon, control and Windows' refused characters), so `../evil` cannot write outside `packages/`.
- `cargo parallax`: duplicate `[[widgets]]`, `[[controls]]` and file-type ids, ids that slugify alike, a file-type
  name with no letter or digit and `android_min_size` with a 0 are errors at parse time (they overwrote each other's
  files); extension names used as Swift structs are PascalCased.
- `cargo parallax publish`: a Microsoft Store product id or tenant is shape-checked before it enters an API path; a
  Flathub `--url` with whitespace or control characters is refused (it injected keys into the manifest YAML); the
  `--dry-run` `xcrun` line quotes every argument outside the shell-safe set.
- `parallax-code-editor` on macOS: a text field's content type (autofill's hint) is held by its window's view and
  released with it; a map keyed by the view's address kept it, and gave it to a later view at the same address.
- `parallax-notifications`, `parallax-push-notifications`, `parallax-location`, `parallax-background-location` and
  `parallax-background-tasks`: a replaced handler gets no more events; the old pump went on delivering what was queued
  for it.
- `parallax-location` and `parallax-background-location`: a failed start or watch reaches the handler with its error
  variant (`NotAllowed`, `NoFix`, `Unsupported`), where the handler always saw `Error::Failed`; native plain text in a
  failed event is taken whole. `parallax-background-location::start` waits for the OS and reports a refused start,
  where it returned `Ok` and failed silently.
- `parallax-location`: a fix with a latitude or longitude out of range is `NoFix`, and an unusable time is `None`
  while the fix stands, where 999 degrees parsed.
- `parallax-background-tasks`: a finished run leaves the running map.
- `parallax-live-activities`: an id at `u64::MAX` is refused, where the next id panicked in debug and wrapped to the
  0 sentinel in release.
- `parallax-long-running-tasks`: `set_progress(NaN)` reports 0, where it was sent as `null`.
- `parallax-desktop-app-lifecycle` (Windows): a `WM_COPYDATA` with a null pointer or a payload over 1 MiB is refused
  before it is read; any local process could send one.
- `parallax-desktop-app-lifecycle` (Unix): a connection that sends nothing times out after 5 seconds and one launch
  message is read up to 4 MiB, where it queued every later launch behind it; an oversized message is dropped, not
  cut.
- `parallax-web-sign-in` (Android): dropping a sign-in clears it, where every later sign-in failed with "a sign-in is
  already open".
- `parallax-web-sign-in`: a 2xx token reply with no `access_token` is no sign-in, and `azp` is checked whatever the
  number of audiences; on the loopback a callback whose state does not match is answered 404 and the wait goes on,
  where a stray request ended the sign-in.
- `parallax-print`: a file path holding a newline prints on every platform (the path was cut at it); on Windows the
  printer DC is deleted and a started job is aborted on every failure path (they leaked and dangled in the spooler),
  and a negative bitmap width is refused before it is multiplied.
- `parallax-in-app-purchases` (Windows): a price in a decimal-comma locale reads right (4,99 was 100 times too large)
  and the micros follow the currency's ISO 4217 minor units; `watch()` registers once, where a second call doubled
  every event.
- `parallax-push-notifications` (Windows): a renewal already running cannot bring back a channel that was
  unregistered; `Register` happens before the handler is added, so a failed one leaves nothing and no push arrives
  twice; pushes that come before `Register` are heard.
- `parallax-push-sender`: an expired APNs provider token is read from the reply's reason and the push is sent again
  once, as FCM already did; a stale 401 clears only its own token, not a fresher one a concurrent send stored.
- `parallax-tray-icon`: events of a dropped tray never reach the next one (their menu ids matched the new tray's
  actions); `Tray::set_menu` logs a menu the OS refused, where it dropped it silently.
- `parallax-global-keyboard-shortcuts`: a shortcut dropped inside its own press handler stays dropped, where the pump
  put it back.
- `parallax-data-table`: End and Home select no cell that does not exist (a table with no columns or rows fired
  `SelectCell`).
- `parallax-diff-viewer`: a misplaced conflict marker is a `DiffParseError` at its line, where it was shown as
  code; a `=======` line in the incoming side is content.
- `parallax-syntax-highlighting`: LSP positions are UTF-16, so a range after an astral character no longer lands one
  position too far right and corrupts an edit; `slice_lines` of an empty or reversed range is empty, where it
  panicked.
- `parallax-kit-base`: a resizable panel removed in the middle of a drag ends the drag, where the next mouse move
  panicked; `word_range_from_chars` stops at 0 where it underflowed.
- `parallax-style`: a huge `transition-delay` saturates, where adding it to the duration panicked.
- `parallax-widgets`: a scroll thumb in a track shorter than its minimum, or in a negative or NaN one, no longer
  panics; the `Segmented` and button-group keys with `n == 0` no longer panic; `Tabs` and `SegmentedControl` with a
  selection past their items stop asking for a frame at the display rate; a plural operand at or past 2^64 keeps its
  last digits, so Russian and Polish plurals are right.
- `parallax-motion`: `Cubic` with a non-finite control point returns NaN, where it spun forever; `generate_samples`
  with a zero or NaN tolerance no longer overflows the stack and stops at float resolution; `Steps::new` truncates
  extra sequences, where it panicked; `TweenSequence` refuses infinite weights and sums in f64; Catmull-Rom
  sampling stops when the midpoint reaches an end.

Fresh install (2026-12-16, Linux, outside the repo): `cargo install cargo-parallax --version 0.10.1`, then a
`cargo parallax new` app with `parallax-notifications` added, built for the host and checked for wasm32, and a
`cargo parallax new --plugin` crate checked, with no path dependency in either.

## [0.10.0] - 2026-12-16

The app as part of the phone and the PC: services the OS offers, from the lock screen and home screen to the tray and Dock.
Ready-made parts (charts, tables, a code editor, a diff viewer, rich text, docking), and start, translate and publish from `cargo parallax`.

### Added

- `parallax-push-sender`: a library for your own server (an Axum handler, a worker), not a UI crate: sends one push to
  APNs, FCM v1, Web Push (VAPID), WNS and UnifiedPush from one `Push` (title, subtitle, body, link, data), in the shape
  `parallax-push-notifications` reads on the device. Ported from Prism's `prism-push`
  ([README](plugins/push-sender/README.md)).
- Right to left on every target: the app's language sets the widgets' `LayoutDirection` and a navigator's `TextDirection`
  (`TextDirection::global`), until the app or the platform sets one. On Android the view reports the resolved OS layout
  direction (configuration changes included) and it still wins; `LayoutDirection::from_locales` reads a locale
  preference list ([i18n.md](docs/i18n.md)).
- `cargo parallax publish app-store --public` submits the uploaded build for App Review (App Store Connect's API: waits
  for processing, makes or reuses the App Store version, attaches the build); `publish flathub --url` writes the Flathub
  manifest for the `.deb` of `package linux`; a `store/` folder of texts and screenshots is written to the App Store
  and Google Play by `publish` ([publishing.md](docs/publishing.md), [publishing-listing.md](docs/publishing-listing.md)).
- `cargo parallax doctor`: one table of the tools the targets need (Rust targets, Android SDK, NDK, JDK, Xcode, simulators,
  Metal Toolchain, wasm-bindgen at the locked version, wasm-opt, Linux packages), each with how it is found, the version
  wanted and the fixing command; `run` and `build` check the same rows first and list every problem
  ([cli-doctor.md](docs/cli-doctor.md)).
- `cargo parallax new <name>`: an app crate (Cargo.toml, parallax.toml, rust-toolchain.toml, `src/lib.rs`, `src/main.rs`) from
  templates, on the facade alone ([new-app.md](docs/new-app.md)); `new --plugin` is unchanged.
- `parallax-home-screen-widgets`: home-screen widgets on iPhone and Android, declared as `[[widgets]]` in
  `parallax.toml` and drawn from Rust surfaces: `register_widget` gives a kind its render function, `reload` writes
  its drawings now and ahead (Prism's timeline). `[[controls]]` adds a Control Center button on iOS 18 and a
  quick-settings tile on Android. Buttons run an `AppAction` without opening the app (`opens_app` also brings it to
  the front); a tap opens it as `AppOpened { by: Widget, page: <kind> }` ([README](plugins/home-screen-widgets/README.md)).
- `cargo parallax`: `[[widgets]]` in parallax.toml; a widget extension's `widget_bundle` (its generated `@main`
  WidgetBundle) and a plugin's `android.app_widget_provider` (one provider subclass, XML and receiver per kind);
  `PARALLAX_APP_ID` in Generated.xcconfig ([ios-extensions.md](docs/ios-extensions.md), [cli.md](docs/cli.md)).
- `cargo parallax package <windows|linux|macos>`: the release build as an installer: NSIS and MSI, `.deb`, AppImage and
  pacman through cargo-packager 0.11, configured from parallax.toml; the Mac's dmg is `build macos --dmg`
  ([publishing.md](docs/publishing.md)).
- `cargo parallax package windows --format msix` writes an MSIX without the Windows SDK, and `publish
  microsoft-store` submits it (`[windows]` in parallax.toml: identity name, publisher, Store ID; `--public` is
  needed, as a certified submission is published).
- `cargo parallax publish play|app-store`: checks a built bundle or `.ipa` against the store's rules and sends it to
  the test track (Google Play's internal, TestFlight); keys come from the environment and are never printed, `--public`
  is needed for a production track, `--dry-run` sends nothing ([publishing.md](docs/publishing.md)).
- `cargo parallax`: `[privacy]` in parallax.toml is written as `PrivacyInfo.xcprivacy` into the iPhone project and the Mac
  bundle, with Apple's reasons and data types checked ([publishing.md](docs/publishing.md)).
- `parallax-widget:<kind>` links reach `on_app_opened` as `AppOpened { by: Widget, page: <kind> }`
  ([app-opened.md](docs/app-opened.md)).
- `parallax-os-surfaces`: the surface tree, its SwiftUI renderer extension (`ParallaxSurfaces`), its RemoteViews
  renderer and its buttons move out of `parallax-live-activities` into a crate of their own, shared with
  home-screen widgets and asking for nothing. `parallax-live-activities` re-exports the parts; apps change nothing
  ([README](plugins/os-surfaces/README.md)).
- Android: `parallax::android::with_application` works with no Activity shown: the shell holds the app's
  `Application` from the first Activity's create or `ParallaxStartWithoutWindow`, so a Live Activity's calls and
  button presses work in an app started without a window ([run-without-a-window.md](docs/run-without-a-window.md)).
- `cargo parallax`: `[[app.file_types]]` in `parallax.toml` registers the files the app opens (iPhone and Mac document types, Android intent filters); an opened file arrives as `AppOpened { by: File }`
  ([cli-file-types.md](docs/cli-file-types.md)).
- `parallax-system-search`: put what the app has in Spotlight (iPhone, Mac); a tapped result arrives as `AppOpened { by: SystemSearch }`. `OpenedBy::SystemSearch` and `OpenedBy::File`. Patch 0225: GPUI's Apple delegates hand non-web `NSUserActivity`s to a registered function.
- `parallax-voice-assistant-actions`: the app's actions as App Shortcuts for Siri and Shortcuts on iPhone; a spoken action arrives as `AppOpened { by: VoiceAssistant }`
  ([services-opened.md](docs/services-opened.md)).
- `parallax-receive-shared-content`: your app in the share sheet, on iPhone (a share extension) and Android (`SEND` intents); what is shared arrives as `AppOpened { by: SharedContent }`
  ([services-opened.md](docs/services-opened.md)). `parallax::set_payload_reader`; `PARALLAX_APP_ID` in the iOS project's `Generated.xcconfig`.
- Android plugins can read the intents that open the app: an `IntentReader` named in the plugin's `application.xml` ([app-opened.md](docs/app-opened.md)).
- `cargo parallax`: `[android.firebase]` (project id, app id, api key, sender id) in `parallax.toml`; `parallax-push-notifications` starts Firebase from it, so an app needs no code, and uses `firebase-messaging` 26.0.3
  ([cli-android.md](docs/cli-android.md)).
- Patch 0224: GPUI's Apple delegates call functions registered for a push token, a push and a home screen shortcut; `parallax-push-notifications` and `parallax-app-icon` no longer swizzle them.
- `parallax-diff-viewer`: GPUI Kit's diff viewer (unified or split patch view, virtualized, highlighted, with folding, selection, annotations and merge-conflict resolution); the widgets' text table gains its 36 strings in every language. See [docs/diff-viewer.md](docs/diff-viewer.md).
- `parallax-rich-text`: GPUI Kit's text view (Markdown and HTML as selectable, streaming text with tables, code blocks, task lists, images, frontmatter and window-wide selection); the code editor's hover draws its Markdown with it. `parallax-kit-base` gains the text boundary, touch selection, auto-scroll and selection files the editor shared. See [docs/rich-text.md](docs/rich-text.md).
- `parallax-syntax-highlighting`: the code editor's highlighter and rope helpers, moved into a crate of their own so rich text and the diff viewer share them; the editor's grammar features forward to it. See [docs/syntax-highlighting.md](docs/syntax-highlighting.md).
- `cargo parallax`: a plugin's App Intents (`app_intents = true`) get their metadata extracted into the iOS app's
  bundle (`Metadata.appintents`), so a Live Activity button runs with the app closed
  ([plugins-apple.md](docs/plugins-apple.md)).
- `parallax-app-icon`: long-press actions (iPhone, Android, the Mac's Dock, Windows' jump list), a badge number (also on
  Linux launchers, by the Unity LauncherEntry D-Bus signal), and progress on the taskbar or Dock
  ([services-background.md](docs/services-background.md)). An icon action's `parallax-icon-action:` link runs its action.
- `parallax-background-location`: follow the person when the app is closed: iPhone's background updates and an Android foreground service; its own crate because Google reviews every app that has it
  ([services-background.md](docs/services-background.md)).
- `parallax-location`: where the device is, once or as it moves while the app is open, on iPhone, Mac, Android, Windows and Linux (the desktop portal)
- `parallax-long-running-tasks`: a job the person started that goes on when the app is closed, with progress shown by the OS: iOS 26's continued processing and an Android foreground service
- `parallax-background-tasks`: refresh and overnight work the OS runs while the app is closed, on iPhone, Mac and Android; the app starts with no window
- `parallax-push-notifications`: the device's token and the pushes that reach the app, on APNs (iPhone, Mac), Firebase
  (configured in code, no Gradle plugin), UnifiedPush, WNS on Windows (`PushService::Wns`) and Web Push on the web
  (`register_web_push`, `PushService::WebPush`, the `WEB_PUSH_WORKER` service worker)
  ([services-phone.md](docs/services-phone.md)).
- `parallax-notifications`: show, schedule, buttons that run an `AppAction`, reply, cancel and the badge count: GPUI's
  own notifications on Windows, Linux and the Mac, `UNUserNotificationCenter` on iPhone, Android's notification
  manager ([services-phone.md](docs/services-phone.md)). `Notification::at` on Windows is a scheduled toast the OS keeps
  (shown with the app closed); `at` on Linux and `every` on Windows and Linux wait in the app while it runs; on Android
  scheduled notifications are scheduled again after a restart. A tapped Android notification or icon action opens the
  app through a `parallax-notification:` or `parallax-icon-action:` link, which the facade makes an `AppOpened`
  ([app-opened.md](docs/app-opened.md)). A tap on a notification Firebase drew itself while the app was closed arrives
  as `AppOpened { by: Notification }`.
- `parallax-permissions`: the one answer to "may the app" (`PermissionAnswer`) every service crate gives, and `open_settings`
- `parallax-live-activities`: Live Activities on the lock screen and in the Dynamic Island, described in Rust as
  small trees of our own parts and drawn by a shipped SwiftUI renderer extension ported from Prism; start, update and
  end, push tokens, `running()` (the activities and their ids after a relaunch), `image(path)` (a file of the app's
  `app.assets`), and buttons that run an `AppAction` without opening the app. A pressed button reaches `on_app_opened`
  as `AppOpened { by: Widget, page: <action> }` before its action is dispatched; presses before `init` wait for it. On
  Android an activity is an ongoing notification drawing its lock-screen surface (Prism's RemoteViews renderer), or with
  a `progress_track` an Android 16 Live Update; buttons start the app without a window ([README](plugins/live-activities/README.md)).
- `cargo parallax`: plugins declare iPhone extensions (a widget, a notification service, a share extension) built
  from their own Swift, each a target of the generated Runner project embedded in the app
  ([ios-extensions.md](docs/ios-extensions.md)).
- `cargo parallax`: iOS entitlements from plugins and the app (`entitlements` in `[package.metadata.parallax.ios]`),
  merged and signed into the app; and Swift conditions per cargo feature (`swift_conditions`), so a plugin's optional
  Swift is only in apps that turn the feature on ([plugins-apple.md](docs/plugins-apple.md)).
- One way in and one list of actions: `parallax::on_app_opened` hears an `AppOpened { by, page, payload }` (by a link,
  notification, icon action, shared content, the tray, a voice assistant or a widget), and `AppAction` is a GPUI
  action with the title and icon the OS shows. Links reach it on every target; on Android an Activity's
  `ACTION_VIEW` intent now reaches GPUI's `on_open_urls` ([app-opened.md](docs/app-opened.md)).
- The app runs without a window: `parallax::run_with_window_when_shown(launch, open_window)` keeps the app's setup
  apart from its window, as `android_main!` does. On Android, `ParallaxStartWithoutWindow.start(context)` starts the
  app's Rust side from a Service, receiver or Worker; on iOS, GPUI's launch runs when the app finishes launching, so
  a background start runs it (fork patch 0223), and the window opens when a scene connects. `parallax::app` starts
  this way ([run-without-a-window.md](docs/run-without-a-window.md)).
- `parallax-web-sign-in`: sign in through the OS's browser (`ASWebAuthenticationSession`, a Custom Tab, or the default
  browser with a one-shot loopback) and OAuth's code exchange with PKCE ([services-accounts.md](docs/services-accounts.md)).
- `parallax-device-account-sign-in`: Apple's sign-in sheet on iPhone and Mac and Google's on Android
  ([services-accounts.md](docs/services-accounts.md)).
- `parallax-in-app-purchases`: products, buy, what is owned and its changes, on StoreKit 2, Google Play Billing and the
  Microsoft Store (`StoreContext`, licence changes) ([services-accounts.md](docs/services-accounts.md)).
- `parallax-store-review`: the store's rating prompt on iPhone, Mac and Android ([services-accounts.md](docs/services-accounts.md)).
- `parallax-biometric-unlock`: face, finger or the device's code on iPhone, Mac, Android and Windows ([services-accounts.md](docs/services-accounts.md)).
- `parallax-screen-control`: lock rotation, hide from screenshots and keep the screen on ([services-accounts.md](docs/services-accounts.md)).
- `parallax-print`: the OS print dialog for a PDF on iPhone, Mac, Android, Windows (`PrintDlgExW`, pages from
  `Windows.Data.Pdf`) and Linux (the desktop's print portal) ([services-accounts.md](docs/services-accounts.md)).
- `parallax-media-keys`: media keys, the lock screen and the media overlay on Windows, Mac, iPhone and Linux; through souvlaki, which
  `parallax-inlay-video` uses on Windows ([services-desktop.md](docs/services-desktop.md)).
- `parallax-global-keyboard-shortcuts`: shortcuts that work while another app is in front, on Windows, macOS, X11 and
  Wayland (the desktop portal) ([services-desktop.md](docs/services-desktop.md)).
- `parallax-device-and-network-info`: device model, OS, version, languages and whether the device is online, on every
  target; the Android network rule ports expo-network ([services-every-app.md](docs/services-every-app.md)).
- `parallax-app-storage`: settings as files, the app's folders and secrets in the OS's keychain (the Android Keystore on
  Android), on every target but browsers' secrets; ports Prism's file store and Keystore code ([services-every-app.md](docs/services-every-app.md)).
- `parallax-desktop-app-updater`: check, download, verify and install an update on Mac, Windows and Linux, through
  cargo-packager-updater ([services-desktop.md](docs/services-desktop.md)).
- `parallax-desktop-app-lifecycle`: one running copy, start at login, windows where you left them and link schemes on
  Mac, Windows and Linux; single-instance and deep-link code ported from Tauri's plugins ([services-desktop.md](docs/services-desktop.md)).
- `parallax-tray-icon`: a tray icon with a menu and a small window beside it on Mac, Windows and Linux (StatusNotifier, no
  GTK), through tray-icon; every other target answers `NotAvailable` ([services-desktop.md](docs/services-desktop.md)).
- Glass over an inlay (video, camera, web page, map, PDF, controls) bends and blurs what the OS draws there, on iOS,
  macOS, Android, Linux and Windows (not yet run on a PC), and over a video, camera or map on the web. Pictures of it
  are taken only while glass lies over it; protected video keeps the fallback colour. An app's own native view gives
  its picture with `NativeView::set_picture_for_glass`.
- `gpui::LiveImage` and `live_image()`: video, camera, 3D and HDR frames that show without drawing the window again, from
  memory (8-bit, or linear half floats tone mapped on the GPU), Core Video buffers, dmabufs or browser elements (fork
  patches 0214 to 0216; [live-images.md](docs/live-images.md)).
- Any number of fingers at once: each taps, presses, drags, pans, pinches and flings on its own, on GPUI's elements, the
  widgets and native views ([many-fingers.md](docs/many-fingers.md)). `MultitouchDragStrategy` says how several fingers
  move one scroll view; `Window::current_touch_id` and `Window::is_touch_down` name the finger behind an event.
- Languages: the app's language is one global (`parallax::widgets::i18n::Language`) that follows the OS and changes
  live, with `rust-i18n` for the app's own text. The widgets' own text (screen reader labels, calendar names) is a
  table per language, and `i18n::number`, `date`, `unit` and more write numbers, dates and units as the language does
  (from Native Shell). Only the languages an app lists ship (`language-de`, …, `all-languages` features). See
  [docs/i18n.md](docs/i18n.md).
- `parallax::test` (feature `test-support`): GPUI Kit's test kit. Render a view in a headless window, click, type, scroll
  and drag it, and read `ElementSnapshot`s of what it painted; `.test_support()` registers an element. See
  [docs/test-kit.md](docs/test-kit.md).
- `parallax_widgets::tree`: a virtualized tree view (`TreeState`, `TreeItem`, the themed `Tree`), ported from GPUI Kit.
  See [docs/tree.md](docs/tree.md).
- `parallax-charts`: line, area, bar, pie, radar, candlestick and sankey charts (ported from GPUI Kit), and `Theme::charts`
  for their colours and motion. See [docs/charts.md](docs/charts.md).
- `parallax-kit-base`: GPUI Kit's variable-size `VirtualList` and unstyled table parts, for the data table. See [docs/kit-base.md](docs/kit-base.md).
- `parallax-data-table`: a virtualized data table (ported from GPUI Kit) and `Theme::table`; two new `Text` strings for its sort button. See [docs/data-table.md](docs/data-table.md).
- `parallax-command-palette`: a command palette (ported from GPUI Kit); `TextField::set_placeholder`, `menu::shortcut_text` public. See [docs/command-palette.md](docs/command-palette.md).
- `parallax-dock-panels`: dockable panels with tab groups, side and bottom docks, zoom and drag to rearrange (the skin over `parallax-kit-base`'s dock, ported from GPUI Kit), `Theme::dock`; six new `Text` strings. See [docs/dock-panels.md](docs/dock-panels.md).
- `parallax-code-editor`: GPUI Kit's code editor engine (rope buffer, wrapping, folding, selections, undo, search, completions, diagnostics, touch selection) with syntax highlighting (one feature per language grammar, off by default; `syntect`; plain text on wasm32), and the styled layer over it (`editor_view`: border and sizes, completion menu, hover and diagnostic popovers, code-action menu, search and replace panel, touch selection overlay) on GPUI Kit's `List`; the right-click menu is the in-app `ContextMenu`. `Theme::code` (with input heights and paddings); `StateStyle::into_refinement` public; the widgets' text table gains the editor's 14 strings in every language. See [docs/code-editor.md](docs/code-editor.md).

### Changed

- `cargo parallax run web` and `build web`: the wasm-bindgen check is `doctor`'s row (the same fix text, all unmet tools
  listed); `CliError::WasmBindgen` is `ToolsMissing`.
- `parallax-widgets`: `Theme::diff` (`DiffTokens`) and `Theme::rich_text` (`RichTextTokens`) hold the diff viewer's row,
  gutter and scroll numbers, the stream fade's timings and the description list's sizes, and derive from the theme's
  text ramp and control sizes (`DiffTokens::derive`, `RichTextTokens::derive`); the diff viewer's and editor's icon
  sizes are the control sizes' icons, and a touch press is remembered for `MotionTokens::touch_press_memory` (twice
  GPUI's multi-tap interval).
- `parallax-inlay`: the measured-size cache keys on `Language::generation` (a number `Language` bumps on every change)
  instead of a copy of the language tag, so a cache lookup no longer allocates; `parallax-widgets` adds
  `Language::generation`.
- Android: the app's language (`Language`) follows the Activity's locale list, per-app languages included, after
  launch and on every change; inlays measure their size per language. parallax-android's hidden `android_main!`
  takes one `Hooks` value instead of separate hook arguments.
- `cargo parallax`: plugins' Info.plist arrays join instead of failing the build (`UIBackgroundModes` from several
  crates), each item once; and a plugin can name keys the app must set (`requires_info_plist`, a reason text the OS
  shows), so a missing one fails the build by name ([plugins.md](docs/plugins.md)).
- `cargo parallax`: `android.target_sdk` defaults to 36 (was 35), the level Google Play asks of new apps and updates.
  An app that sets 35 keeps it.
- GPUI is [zed-industries/gpui](https://github.com/zed-industries/gpui) `dbda355` (2026-12-14, was `322df1c`). Its
  breaking changes reach apps that use those APIs: see Migration below.
- `list` and `uniform_list` overscroll as `div` scroll containers do (a bounce on iOS and macOS, a stretch on Android),
  and only one of several nested scroll views moves with a pan ([overscroll-lists.md](docs/overscroll-lists.md)).
- wgpu is 31 (was 30; patch `0000-wgpu-30` is gone). `parallax::android::gpu_backends()`'s `wgpu::Backends` and
  `parallax_3d::wgpu` are wgpu 31's: an app that names wgpu types adds `texture_binding_view_dimension: None` to its
  `TextureDescriptor`s, and `Queue::submit` and `TextureFormat::is_srgb` (now `has_srgb_suffix`) follow wgpu 31.

### Deprecated

- `ScrollPhysics::carried_momentum`: nothing reads it since flings in a row speed up on their own. It goes no earlier
  than 0.11.

### Fixed

- Debug builds on the Android emulator no longer crash when native views first show: the emulator's Vulkan driver
  crashed on wgpu's debug labels, which are off there now (`WGPU_DEBUG=1` turns them back on).
- Windows release builds of `cargo parallax new` apps and hello open no console window beside the app.
- Android's tab bar shows every tab: Material's Expressive `ShortNavigationBar` laid out only the first item in a GPUI
  row; the bar is Material 3's `NavigationBar` now.
- A dialog's and a sheet's close button shows the icon set's "x" at the button's icon size: the font's "×" glyph sat
  small and below the title's line.
- Right-to-left text wraps at its words in a flex item: the min-content width segmented glyphs in paint order, which runs
  backwards for right-to-left text and measured the whole line (patch 0173).
- `ScaleGestureRecognizer` (public in the gestures module) no longer panics when `accept_gesture` follows `add_pointer` before any
  event reaches `handle_event`; its focal point starts at the touch (patch 0015).
- Windows: a click on a native menu bar opens the menu in any GPUI window; GPUI no longer treats the press as a mouse event
  (patch 0227), so the plugin's own workaround is gone.
- Windows: the native menu bar draws in an opaque window (it was an empty strip that took clicks), and the video
  inlay's poster shows before playback instead of black. Only a transparent, blurred or Mica window now goes without
  GDI's redirection bitmap (patch 0228).
- macOS: a web link opened by Handoff or a Universal Link reaches the app's link handler again when a Spotlight hook is
  registered (it was answered as handled and dropped); only other activity types go to the hook, as on iOS.
- A huge HDR, EXR, PNG, AVIF or gain map JPEG that claims a vast size now fails to load with an error instead of
  exhausting memory: its declared size is checked against GPUI's decoded-size limit (at 16 bytes per pixel) before any pixel is allocated.
- Windows: a new window stays on the screen's work area. One nearly as tall as the screen no longer opens with its
  title bar above the top, and one larger than the work area is shrunk to fit (not below its min size) instead of
  hanging below the taskbar; positions that already fit stay as asked (patch 0226).
- `parallax-live-activities` on Android finds its Live Updates after a relaunch: `running()` reads the active notifications
  (the id and kind are kept in their extras) and new ids start past the highest one found, not at 1.
- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `parallax-print` on Windows prints the pages the dialog chose (all, or the page ranges typed) and opens the dialog on the
  window's own thread, not a worker.
- `cargo parallax run ios --simulator` signs the app and every extension ad hoc with their entitlements, so App Group
  widgets draw on the simulator ([cli-ios.md](docs/cli-ios.md)).
- `parallax-home-screen-widgets`: an Android quick-settings tile with `opens_app` delivers its press once, through
  the launcher Activity's intent (`parallax-control:<action>`) only, not also as a broadcast.
- `cargo parallax`: the generated `ParallaxSurfaces` bundle lists `ParallaxLiveActivity()` only when the app depends on
  `parallax-live-activities` (new `ios.extension_widgets`, [ios-extensions.md](docs/ios-extensions.md)).
- Android: the Choreographer loop parks while GPUI is idle (no presented or requested frame), so a static
  screen no longer wakes the UI thread at display rate; input, insets, surface events and GPUI's frame
  demand wake it.
- Icons: every `IconSet::default()` shares one built-in table, and an icon that has not moved or changed is not built
  again on each repaint.
- iOS: quick flings in a row speed up as UIKit's do. A list keeps gliding while another is flung, and a tap just after a
  bounce settles is no longer lost.
- A second finger no longer moves, restarts or ends another finger's drag in a widget or the navigator's back swipe.
- Android: fingers on several native views, or on a view and the page, are separate gestures; a rejected palm cancels
  only its own finger.
- macOS: a finger on the page no longer ends a gesture in a native view. Web: a finger whose end never came is
  cancelled, and a field can be tapped while another finger is down.
- `parallax-widgets`: a finished Cupertino refresh puts the content back (its inset was left behind); an empty detent
  list keeps the bottom sheet's default 9/16 cap; the segmented control keeps the thumb's child slot before a
  selection, so a press picks the segment under it; a masked caret stays on a character boundary with a multi-byte
  separator; a masked number's fraction limit applies without a group separator; an `ElasticList` with no rows
  paints; a default-open popover registers its deferred context; a zero- or over-full elastic menu ignores rows it
  cannot draw instead of panicking; the calendar's month paging and year-view Enter stay inside the bounds and
  offered years; a narrow time dial classifies its inner ring as it paints; a non-finite progress bound does not
  panic; a snapped value never falls below its minimum; a switch disabled mid-drag drops the grip;
  a `DatePicker::set_date_time` the bounds refuse keeps the old time; ink takes the part's own text colour, a zero-duration ink is instant and finite, and a fade-in longer
  than the radius keeps asking for frames; the floating toolbar's gap folds with it; the elastic menu's start row is
  one of its rows; the generic overlay's screen and hint use its own frame; the elastic virtual list takes finger
  drags and a scaled scrollbar thumb keeps its minimum; catching a fling stops it and a fast swipe flick does not
  overshoot; a carousel whose pages shrink returns to a shown page; an empty list steps safely and a shrinking one
  clamps its selection; an alert with no footer, content or other way out for a pointer gets an OK button,
  which answers like Enter (`on_ok`); the time dial takes finger drags.
- `parallax-motion`: a zero-width `Interval` is a step at its point instead of NaN (and a debug panic);
  `springify().damping_ratio(..)` takes Reanimated's 550 ms duration form, and a layout move's
  `.springify().duration(..)` is respected; a run latches its reduce-motion reaction on its first frame, so changing
  the setting mid-run no longer rewinds or freezes it.
- `parallax-style`: a gradient background replaces a solid at once instead of fading the solid to transparent.
- `parallax-system`: an empty share text no longer adds a leading newline to the copied/emailed body.
- `parallax-inlay-pdf` (web): a page index cannot overflow its `#page=`; `parallax-inlay-video` (web): an empty
  title and artist clear the OS controls; `parallax-inlay-camera` (web): the barcode scanner stops with the
  camera.
- `parallax-notifications`: a zero `every` interval is an error, not a timer that spins forever; `parallax-passkeys` on Windows asks for indirect attestation, as the other targets do; `parallax-push-sender` drops a rejected (401) cached FCM token and retries once with a fresh one.
- `parallax-app-storage`: `.` and `..` are not keys, and durable files are written atomically; `parallax-app-icon`: a NaN progress means none; `parallax-style`: a spring overshoot no longer hands GPUI a negative shadow blur; `parallax-kit-base`: panel indices out of range are ignored instead of panicking.
- `parallax-desktop-app-lifecycle`: names and link schemes are validated, and launches at the same moment hand off to the first copy; `parallax-desktop-app-updater` installs only over https; `parallax-tray-icon` keeps its menu when setting a new one fails; `parallax-command-palette` notifies a changed selection on reinstall.
- `parallax-location`: `watch()` reports a provider that failed to start, and start and stop are atomic; `parallax-push-notifications` on Windows plans again after a failed channel renewal, and on UnifiedPush a waiting `register` is answered when the service fails or unregisters, not left hanging; Apple push and background-location timeouts are per waiter; `parallax-web-sign-in` reads the loopback request until its head ends, Android refuses a second sign-in at once, and the web push page listener registers once.
- Native races and trust gaps: Android Billing claims its reply before the async details query; `parallax-permissions` records a first-ask denial so `blocked` is reachable; `parallax-background-tasks` cancels before it resubmits and builds its event JSON with `JSONSerialization`; Windows print checks the BMP header against the buffer before GDI; the planned menu bar's HWND is looked up again through the window handle.
- `parallax-code-editor`: LSP edits are converted against one snapshot and applied as one descending batch instead of corrupting later ones, and semantic tokens, document colours and inlay hints are dropped when the document moved on; `parallax-charts` rejects NaN dashes (an endless loop) and negative or NaN sankey values; `parallax-data-table` ignores stale column indices; `parallax-diff-viewer` bounds-checks custom highlighter ranges; registry locks recover from poisoning, and plot and inlay scope stacks restore their depth after a panic.
- Hostile numbers and stale indices: the sliders clamp at store (crossed ranges are ordered), a tooltip's Escape latch is released when either input leaves, NaN detents and zoom scales are sanitised, the roving step, `ring_points`, `virtual_list` and menu `items_at` are total, a `TextField`'s UTF-16 conversion floors at a character boundary, the i18n decimal exponent is bounded, and the generic checkbox is one `Check` value. The CLI's web server caps connections at 32 and reads only the ranged part of a file.

### Migration

In full: [migrations/0.10.md](docs/migrations/0.10.md). Parallax's own APIs and tools; an app that uses none of these changes nothing.

| Before | After |
|---|---|
| wgpu 30 (`parallax::android::gpu_backends()`, `parallax_3d::wgpu`) | wgpu 31: add `texture_binding_view_dimension: None` to your `TextureDescriptor`s; `Queue::submit` and `TextureFormat::is_srgb` (now `has_srgb_suffix`) follow wgpu 31 |
| `android.target_sdk` defaults to 35 | 36; an app that sets 35 keeps it |
| `android_main!` with separate hook arguments (the hidden macro of `parallax-android`) | one `Hooks` value (`Hooks::NONE` hears nothing) |
| `CliError::WasmBindgen { have, want }` | `CliError::ToolsMissing(Vec<String>)`, with every unmet tool of `doctor` |

From GPUI `dbda355`; its [release notes](https://github.com/zed-industries/gpui/tree/dbda355/release_notes/breaking) have
the full steps. An app that uses none of these changes nothing.

| Before | After |
|---|---|
| `TouchEvent::time_stamp`, `.with_time_stamp(..)` (ours) | `TouchEvent::timestamp`, `.with_timestamp(..)` (GPUI's own field now) |
| `FontFeatures(Arc::new(vec![("tnum".into(), 1)]))`, `.0` | `FontFeatures::new([(name.parse::<FontFeatureTag>()?, 1)])`, `.tag_value_list()` |
| `let task: Task<()> = executor.timer(d)` | a `Timer`: `.await` as before, or `executor.spawn(executor.timer(d))` for a task |
| `BackgroundExecutor::scoped`, `scoped_priority` | owned inputs in `spawn`ed tasks, awaited together |
| `WindowParams::bounds` (an own backend) | `window_bounds`, applied before `open_window` returns |
| `guess_compositor` (Linux) | `App::compositor_name` |
| Font families `.ZedSans`, `.ZedMono`, `Zed Plex Sans`, `Zed Plex Mono` | `IBM Plex Sans`, `Lilex` |
| Feature `screen-capture` and its APIs | a capture library of the app's own |
| Feature `windows-manifest` on GPUI | the same feature on the Windows backend; on by default as before |
| `Underline { pad, .. }` | `wave_thickness` |
| A custom element that aligns its text only in paint | align in prepaint; `line_clamp` counts hard line breaks too |
| `env_logger::init()` inside a `#[gpui::test]` | `try_init()`, or nothing: the macro installs one |

Fresh install (2026-12-16, Linux, outside the repo): `cargo install cargo-parallax --version 0.10.0`, then a
`cargo parallax new` app with `parallax-notifications` added, built for the host and checked for wasm32, and a
`cargo parallax new --plugin` crate checked, with no path dependency in either.

## [0.9.0] - 2026-12-12

A new line: the OS's own views as elements of a Parallax page (inlays), Parallax inside existing native apps (native
islands), and passkeys. It breaks who gets the pointer over a native view, and two crates have new names (the old ones
keep working for this line). GPUI stays at zed-industries/gpui `322df1c`; the 0.7 compatibility patches stay too.
Migration guide: [docs/migrations/0.9.md](docs/migrations/0.9.md).

Fork `parallax-gpui*` `0.3.1-parallax.0.gpui.20261209.6.g322df1c`.

Run on the iPhone simulator and the Android emulator, and by CI's checks; the inlays have not been run by hand on real
phones or a Windows PC, nor the passkey sheets against a real website ([known-gaps.md](docs/known-gaps.md)).

Fresh install (2026-12-12, Linux, outside the repo): `cargo install cargo-parallax --version 0.9.0`, then new-app.md's
app and a `cargo parallax new --plugin` crate, each built for the host and checked for wasm32, with no path dependency
in the app's lock file. The app also built with every inlay crate, and for Android with `parallax-inlay-controls` and
`-web-view`.

### Added

- Inlays: the OS's own views as elements, in new plugins. `parallax-inlay` is the engine (pools, one batch of changes
  per frame, sizes measured inside layout, `InlayScrollGroup` for scrolling lists); `parallax-inlay-controls`, `-app-bars`,
  `-web-view`, `-video`, `-map`, `-camera`, `-pdf` and `-pay-button` are the kinds, drawn by Parallax's widgets or a placeholder where an
  OS has none. Swift on iOS and macOS, Kotlin on Android, WebView2, Media Foundation, PDFium and MapLibre on Windows,
  WPE WebKit, GStreamer, PDFium and MapLibre on Linux (Wayland), DOM elements on the web; see
  [inlay.md](docs/inlay.md). Without `.background_color` an inlay sits on the theme's background. Tab goes into and out of
  web page, map and PDF inlays on Windows and Wayland (`InlayImplementedInRust::tab_stops`).
- GPUI fork (patches 0180-0188): a native view takes a shape (antialiased rounded holes on Metal, Direct3D 11 and
  wgpu), can sit above GPUI's content (macOS, iOS), and takes its own touches while GPUI still wins a drag that scrolls
  (iOS, Android); native views in one scroll container move as one; the iOS back swipe starts over native views too; see
  [native-view-style.md](docs/native-view-style.md).
- Scrolls over a native view that shares its input go to whoever can still scroll that way, the view first, then the
  page; decided once per scroll (`NativeView::set_can_scroll_towards` and `owns_current_scroll`, `ScrollTowards`,
  `InlayImplementedInRust::can_scroll_towards`, `ScrollableEdges`). A web page or PDF inlay inside a scrolling page hands
  scrolls on at its edge. On the web an HTML element shown with `SharedWithPage` shares the wheel and a finger's drags
  the same way; see [native-view-shared-input.md](docs/native-view-shared-input.md).
- Native views and the keyboard: Tab and Shift+Tab go into a native view, through its parts and out
  (`NativeView::set_tab_stops` and `leave_focus` where the app forwards keys: Windows and Wayland). A field of the app
  or page around an island takes the keyboard from GPUI's field, which blurs. Native views under a dialog take no
  pointer, keyboard or screen reader input. macOS: the first click on a native view in a background window acts; see
  [native-view-focus.md](docs/native-view-focus.md).
- Native islands: parts of a Parallax app inside an existing SwiftUI, UIKit, Compose or Android Views app
  (`parallax::native_islands!`, `ParallaxNativeIsland` in Swift and Kotlin, `cargo parallax build ios|android
  --native-islands-package`); see [native-islands.md](docs/native-islands.md).
- `parallax-passkeys`, a new plugin: create a passkey and sign in with one through the OS's own sheet on iOS, macOS,
  Android, Windows and the web, with WebAuthn's JSON in and out; see [passkeys.md](docs/passkeys.md).
- `cargo-parallax`: `cargo parallax inlays [--check]` writes an inlay plugin's Rust, Swift and Kotlin from its specs
  (new crate `parallax-inlay-code-generator`); see [cli-inlays.md](docs/cli-inlays.md).
- `cargo-parallax`: an Android app's Activity supports picture in picture, so a video can ask for it.
- `cargo-parallax`: plugins may carry Swift for macOS as well as iOS (`[package.metadata.parallax.apple]` for both,
  `.ios` and `.macos` for one), each as a Swift module that can import the plugins it depends on; and Kotlin, Compose
  and resources on Android (`android.kotlin`, `.compose`, `.resources`); see [plugins.md](docs/plugins.md).
- `cargo-parallax`: `[package.metadata.parallax.android] dependencies`, Maven coordinates (`group:artifact:version`) merged into the generated Gradle project as `implementation` lines, so a plugin or app can use an Android library such as MapLibre; see [plugins.md](docs/plugins.md).
- `parallax-widgets`: `VirtualList::item` builds each row as the app's own element instead of a `ListRow` (a feed of
  posts or cards; the list is then ARIA's `feed`), and `VirtualListState::push_rows(n)` adds a page at the end while
  the list keeps its scroll position and measured row heights (`set_rows` starts over).
- `parallax-widgets`: `SizeClassLayout` is `Styled`, so a full-height child (an app shell) gets a height
  (`.h_full()`); `VirtualList::track_scroll(&ScrollHandle)` mirrors the list's offset into a scroll handle for
  scroll-linked effects (`TabBar::hide_on_scroll`, `AppBar::scroll`, parallax-style's `scroll_value`); the `Typeset`
  trait (a ramp role on any `Styled`, times the OS text scale) is public; `text_field::Command` (with `Unit`) is a
  public action, so an app's Edit menu dispatches a field's `Cut`, `Copy`, `Paste`, `Undo`, `Redo` and `SelectAll`.
- GPUI fork (patch 0179): `ObjectFit` is `Clone`, `Copy`, `Debug`, `PartialEq` and `Eq`, so an app keeps one value
  for several images.
- `parallax-widgets`: the generic `Button` and `Combobox` take `.sizing(Width)` and `.max_w(px)` as the other generic
  fields do: `.sizing(Width::Fill)` makes a full-width button (its content centred) or a combobox that fills its
  column, its list and sheet following (`ElasticButton` and `ElasticCombobox` have the same setters).
- `parallax-motion`: `AppReduceMotion`, the app's reduce-motion setting between the OS's and each motion's. `Theme::set`
  sets it from `theme.motion.reduce_motion`, so `window.animated`, chains, presence, layout transitions, navigators
  and parallax-style's transitions follow the theme's setting as the widgets do (they followed only the OS).
- `parallax-widgets`: a client-decorated Linux window (GNOME) is framed as GNOME's own: the `Scaffold` rounds it by
  libadwaita's 15 px window radius, outlines it and casts libadwaita's window shadow in a transparent inset, resizes it
  from its edges with the resize cursors, and squares it up while tiled or maximized (gpui-kit's `window_border.rs`).
  Its title bar is a libadwaita header bar there: 46 high, round window controls (on Linux `ScaffoldTokens`'
  `title_bar_height` and `title_bar_padding` default to libadwaita's 46 and 7, were 34 and 12). New: `ScaffoldTokens::window_radius`
  and `window_inset`, `window_corner_radii(window, cx)` for content painting into a window corner, and
  `WindowChrome::draws_bar(window)`, so an app puts its menus in the title bar when the Scaffold draws one. Dialogs,
  sheets and their scrim stay inside a client-decorated window's frame and follow its corners. Migration:
  an app that painted the whole window behind its `Scaffold` drops that fill, or it covers the shadow's room.
- `cargo-parallax`: `[app] assets = "<dir>"` in parallax.toml copies a directory into every build as it is (videos,
  pictures, data files the app opens at run time): the APK's `assets/` on Android, the bundle's `assets/` on iOS
  (copied before Xcode signs) and macOS (`Contents/Resources/assets/`), the site's `assets/` on the web, `assets/`
  next to the binary on Linux and Windows; the copy is redone every run ([docs/cli-assets.md](docs/cli-assets.md)).
- `cargo-parallax`: `shot` and `record` take `--size <w>x<h>` and `--scale <n>` over `[shot] size` and `scale`, for
  shots of one app at several sizes.
- `cargo-parallax`: `run web`'s server answers `Range` requests (`206 Partial Content`, `Accept-Ranges: bytes`), which
  Safari needs to play any video, and serves `.avif`, `.m4s` and `.m3u8` with their media types.
- `parallax`: on the web `run` makes the browser's fetch (GPUI's `FetchHttpClient`) the app's HTTP client, so images
  by URL load (`img("https://…")`, `Resource::Uri`); GPUI's default client refused every request. An app's own
  `set_http_client` in `launch` replaces it.
- `parallax-widgets`: `ScaffoldTokens::title_bar_fill` (`TitleBarFill::Ground` or `Bar`): what a title bar the
  Scaffold draws paints. `parallax-looks`' Donux look sets `Bar`, so a client-decorated GNOME window's title bar is
  libadwaita's header bar colour (`theme.material.bar`), not the window's ground.

- Web islands: `<parallax-island pointer-input>` says who gets the wheel and a finger's drags over an island:
  `page-only`, `shared-with-page` (the default) or `island-only` ([web-islands-input.md](docs/web-islands-input.md)).
- Guide: how to make a widget (a live example with a shader of its own), how to make an inlay (worked example
  `examples/inlay-wheel`), inlays, native islands, and which of them to use when. Feature pages open with a summary and
  why the feature exists. The agent skill teaches the same steps before its reference.

### Changed

- **Breaking:** who gets the pointer over a native view is its style's choice (`NativeViewStyle::pointer_input`), and
  the page's by default on every target, so a page scrolls over a video on macOS too. Say `ViewOnly` or
  `SharedWithPage` for what macOS and the web did before. `parallax::android::forward_touches` is gone. All the names:
  [migrations/0.9.md](docs/migrations/0.9.md).
- Web islands: the wheel scrolls the page unless the island's content uses it, and an inner list takes a vertical swipe
  while it can scroll. `touch="demo"` covers fingers only.
- Android plugins reach activity results and dialogs through `ParallaxActivityHost.of(activity)`, so they also work in
  another app's Activity. `ParallaxActivity` keeps its methods.
  `ParallaxActivityHost.startIntentSenderForResult` brings a Play services resolution's result back there, and
  `parallax::android::gpui_view_position_in_activity_content` says where GPUI's view is in the Activity's content.
- `cargo-parallax`: a plugin's `ios.sources` compiles its subdirectories' files too, and `android.permissions` must be
  full names (`android.permission.CAMERA`): Android ignores any other without a word.
- `parallax-native-ui` is now `parallax-system` (plugins/system; paths `parallax_system`, example `system-example`),
  and `parallax-presets` is now `parallax-looks` (plugins/looks; paths `parallax_looks`). The old crates stay for one
  line as shims that only re-export the new ones. On Android the plugin's Java package is
  `io.github.xuckless.parallax.system` (class `SystemUi`); its iOS header is `ParallaxSystem.h`.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- iOS: flinging again while a list still moves makes it go faster, by Flutter's rule (GPUI fork, patch 0209:
  `ScrollPhysics::carried_momentum`, Flutter's `carriedMomentum`); UIKit's own lists build up more speed than that.
  Android's flings don't add up, as on Android.
- Android: `parallax::android::in_surface` shows its view again, an Activity with native views is freed when it
  closes, and native views hear the mouse's hover.
- `parallax-widgets`: a text field or combobox whose view moves to another window hears focus and blur there.
- GPUI fork (patch 0195): a `list` inside a scrolling page no longer moves together with the page: a scroll moves the
  list, and at its edge the page.
- `parallax-android`: `parallax::android::launch_args()` also passes the `page`, `place`, `route`, `open` and
  `autoscroll` intent extras (`am start --es place explore`), so the widgets example opens a page and the demo a
  place or route on Android, as on the other targets; only `look` and `appearance` reached the app before.
- `parallax-widgets`: a toast's `ToastPart::Action` and `ToastPart::Close` styles reach the buttons' surfaces
  (`ButtonPart::Surface`, in the buttons' own states), so an app colours the action's label and gives the close
  button a hover fill that suits its toast; they styled only the buttons' outer box before.
- `parallax-widgets`: a multi-line `TextField` no longer draws its first line on its top border: it sits where a
  one-line field's text does. The generic `Select` and `ElasticSelect` take `.reserve_helper(bool)` as `TextField`
  does, so a select in a row drops its empty helper room and its value lines up with the fields beside it.
- `parallax-widgets`: `TabStacks` builds and lays out only the shown tab's stack; hidden tabs keep their navigators and
  pages but cost nothing per frame. `Scaffold`'s drawer is edge to edge as Material's `Drawer`: no close button, no
  side or bottom padding. A floating `TabBar` (Liquid 27) with more items than fit narrows them toward the touch
  minimum and keeps its margin at the sides, instead of running off the screen. An unfocused text field whose text
  was set (a `ColorPicker`'s hex, a `SpinButton`) no longer scrolls the page around it to its caret on its first
  frame; only a focused field reveals its caret, as Flutter's. A switch's off track and a progress bar's groove skip a
  colour role equal to the primary, so a look whose focus ring is its accent no longer draws "off" as "on".
- `parallax-widgets`: a generic `ButtonGroup` in `Mode::Action` reports every press as the pressed button's bit
  (`1 << i`), so an app can tell its buttons apart (it reported nothing). Pass it mask 0. A `Calendar`'s seven columns
  share a container narrower than seven touch targets (Flutter's day grid), so a month fits a 320 px card and a
  smaller `Day` part (`.part(CalendarPart::Day, |s| s.size(px(38.)))`) is no longer held 48 px apart.
- `parallax-widgets`: a `TabBar` item's badge sits on its icon's top end corner (Flutter's `Badge` on a
  `NavigationBar` icon) instead of the indicator box's, which a look with a thin indicator (Doors 11's 3 px pipe)
  made narrower than the icon, drawing the count over the glyph. Looks with a pill indicator draw it where they did.
- `parallax-3d`: a `Viewport3d` draws its scene at its own top left corner; under a clipping parent it was placed
  below its native view and hidden.
- `parallax-motion`: a page under an opaque route whose push finished is built (its state kept) but no longer laid
  out, prepainted or painted (Flutter's `_Theatre`), so nothing on a covered page believes it shows; a pop or a back
  gesture shows it again from its start. A hero flight back to it starts on the frame that shows it.
- `parallax-widgets`: the elastic (generic) `SpinButton` hugs its control instead of a fixed 300 px box, so spin
  buttons side by side no longer overlap; `.width` widens the box but never shrinks it below the control.
- `parallax-widgets`: a `Combobox` given a width (`.w_full()`) stretches its field to it, as a `Select` does,
  instead of hugging the field's text.
- GPUI fork (patch 0162, fork revision 5): a debug build no longer crashes (stack overflow, SIGBUS on iOS) when it
  decodes an AVIF: rav1d runs on a thread of its own with an 8 MiB stack instead of a background worker's (512 KiB
  on Apple's GCD). The workspace and `cargo parallax new --plugin`'s template build `sqzer-rav1d` optimized in
  debug too (`[profile.dev.package.sqzer-rav1d] opt-level = 3`), so AVIFs decode fast there.
- `cargo-parallax`: a debug web build links an 8 MiB wasm stack (rustc's default is 1 MiB), so an AVIF no longer
  overflows it ("memory access out of bounds") in an app that builds rav1d unoptimised.

### Migration

- `parallax-native-ui` to `parallax-system`: change the dependency to `parallax-system` and every `parallax_native_ui`
  path to `parallax_system`. Code that names the Java class `io.github.xuckless.parallax.nativeui.NativeUi` uses
  `io.github.xuckless.parallax.system.SystemUi`. The shim `parallax-native-ui` keeps old code compiling for one line.
- `parallax-presets` to `parallax-looks`: change the dependency and every `parallax_presets` path to `parallax_looks`.
  The shim `parallax-presets` keeps old code compiling for one line.
  Details: [migrations/0.9.md](docs/migrations/0.9.md).

## [0.8.0] - 2026-12-10

A new line, opened early by owner decision (2026-12-10) for one break: GPUI gains CSS transforms, which add a field to
a few public GPUI structs (`scripts/semver-check.sh --fork`: `line`). Every Parallax crate passes
`scripts/semver-check.sh` against 0.7.1. GPUI stays at zed-industries/gpui `322df1c`; the 0.7 compatibility patches
(AccessKit 0.25, wgpu 30, patch 0175) stay too. Migration guide: [docs/migrations/0.8.md](docs/migrations/0.8.md).

Fork `parallax-gpui*` `0.3.1-parallax.0.gpui.20261209.4.g322df1c`.

Fresh install (2026-12-11, Linux, outside the repo): `cargo install cargo-parallax --version 0.8.0`, then new-app.md's
app and a `cargo parallax new --plugin` crate each build for the host and pass `cargo check --target
wasm32-unknown-unknown`; neither lock file has a path dependency.

Known issue: on CI's Android emulator, hello's Accessibility list no longer reports itself scrollable to uiautomator
(`android-smoke`'s `hello-a11y.tsv` row); the cause is open, for 0.8.1.

### Added

- New plugin crate `parallax-style` ([plugin-style.md](docs/plugin-style.md), [plugin-style-motion.md](docs/plugin-style-motion.md)):
  CSS `transition` for any element (`.transition(Props::COLORS | Props::OPACITY, Spring::SNAPPY)`, colours blend in
  OKLab, `@starting-style`), Tailwind variants (`.data`, `.at`, `.dark`, `.motion_reduce`), shared-element and layout
  morphs (`.layout_id`, `.morph_layout`, each edge on its own motion), stagger, keyframes with loop / reverse / mirror
  repeats, scroll and view timelines, and Tailwind's named animations, easings and durations as presets. Ports
  Motion's stagger (MIT), Flutter's `BoxShadow.lerpList` and Tailwind's values (MIT).
- Fork patches 0176–0178: rotation, skew, non-uniform scale and mirroring in `Window::with_paint_transformation`, drawn
  by the wgpu, Metal and D3D11 renderers (0176); CSS transforms on every element, `.rotate(degrees(15.))`, `.skew_x(..)`,
  `.scale(..)`, `.scale_xy(..)`, `.transform_origin(..)` (0177); hit testing that follows them (0178)
  ([paint-transform-affine.md](docs/paint-transform-affine.md)). A clip inside a rotated element clips to its bounding
  box, and a strong up-scale softens edges.
- `parallax-motion`: `Oklab` colour values (springs between colours without a hue sweep), `Spring::from_duration_bounce`
  (SwiftUI's and Flutter's duration and bounce), the `span` module (two edges, the leading one in the direction of
  travel faster; the tab bar's pill and layout morphs share it) and `central_difference`.
- The facade's `hot-reload` feature: upstream GPUI's hot patching under `dx serve --hot-patch` on desktop
  ([hot-reload.md](docs/hot-reload.md)).
- The layout inspector edits a pinned element's style live and copies it as code ([inspector-style-edit.md](docs/inspector-style-edit.md)).
- `cargo parallax shot` and `cargo parallax record`: a PNG, a frame strip or a video of the app on a headless Weston
  (Linux first, [cli-shot.md](docs/cli-shot.md)).
- `cargo parallax` icons and splash screens, ported from .NET MAUI's Resizetizer: `[app.icon]` with a foreground
  layer, scale and tint (Android adaptive icons, web favicons) and `[app.splash]` for Android, iOS and the web
  ([cli-icon-splash.md](docs/cli-icon-splash.md)).

### Changed

- `TabBar` and the navigation shell's bottom bar slide one pill between items instead of fading the old one out and
  growing the new one; `TabBarMotion::trailing` sets the trailing edge (default: 15% slower than the leading one).

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `Motion`: a target that moves every frame (a dragged slider, a resize) advances each frame again instead of
  freezing; a non-finite target is ignored. `Presence` no longer re-adds an exiting child when exits are off.
- Widgets: a sheet closes its own dialog, never one opened over it (select list, date picker, menu, overlays); a
  `VirtualList` select-all no longer builds a set of every row; the spin button repairs its range before clamping;
  segmented controls and button groups survive shorter label lists; a control disabled while held lets go; the
  slider reports its value, minimum and maximum to accessibility and steps by keyboard; held-but-still controls stop
  asking for frames; the calendar and date picker take today's date; the date picker's field reverts a date the
  calendar refuses; pickers forward focus.
- Icons: SVG attribute parsing handles unquoted values, comments, CDATA and odd point lists; rounded `rect` radii are
  completed and clamped as SVG says.

### Migration

- GPUI: `Style` and `StyleRefinement` have a `transform` field; struct literals listing every field add it (or end
  with `..Default::default()`).
- GPUI: `Quad`, `Shadow`, `Underline` and `PolychromeSprite` have a `transformation: TransformationMatrix` field, and
  `Quad` a `pad` field; code building them directly sets `TransformationMatrix::unit()` and `Default::default()`.
- GPUI: `Window::paint_transform()` is deprecated; read `Window::paint_transformation()`.

## [0.7.1] - 2026-12-09

GPUI now comes from the official [`zed-industries/gpui`](https://github.com/zed-industries/gpui) repository, pinned
to `322df1c` (2026-12-09), instead of the gpui-pre 0.3.16 snapshot crates (Zed `344bcda`). A patch release on the 0.7
line: nothing an app sees breaks (`scripts/semver-check.sh` on every facade and plugin crate,
and `--fork` on `parallax-gpui` against the `0.3.16-parallax.8` 0.7.0 shipped). No migration.

Fork `parallax-gpui*` `0.3.1-parallax.0.gpui.20261209.2.g322df1c` (same crate names; [gpui-fork-versions.md](docs/gpui-fork-versions.md)
explains the version and why it sorts below `0.3.16-parallax.8`).

### Changed

- GPUI fixes and changes from Zed and zed-industries/gpui since `344bcda`, through the fork: a click ends an IME
  composition on macOS; Wayland highlights the active IME segment and moves the caret to it, and layer-shell windows
  take the size the compositor assigns; Windows shapes Arabic combining marks at the right offset; each window caches
  its glyph lookups; images read from files stop at 128 MiB and remote ones at 32 MiB with a 60 s timeout; web
  requests honour their timeout and are aborted when dropped; on Windows, sleep, wake, power-mode and display-change
  callbacks run from a foreground task instead of inside the window procedure.
- GPUI's debug environment variables are `GPUI_*` instead of `ZED_*`: `GPUI_HEADLESS`, `GPUI_MEASUREMENTS`,
  `GPUI_DEVICE_ID`, `GPUI_FONTS_GAMMA`, `GPUI_FONTS_GRAYSCALE_ENHANCED_CONTRAST`,
  `GPUI_FONTS_SUBPIXEL_ENHANCED_CONTRAST`.
- Unchanged on purpose for the 0.7 line, by fork patches the next line drops: AccessKit stays 0.25 (official GPUI is
  on 0.24; patch `0000-accesskit-0.25`), wgpu stays 30 (official GPUI moved to 31, which `parallax::android::gpu_backends`
  and `parallax-3d` would expose; patch `0000-wgpu-30`), and `PlatformAtlas`, `HeadlessAtlas` and two rustdoc-only
  modules keep 0.7.0's shape (patch 0175).
- Fork patch 0174: the Apple build script finds GPUI by its `gpui` library, so macOS and iOS builds work with the fork's
  renamed package.
- Tooling: `scripts/sync-upstream.sh [REV]` vendors zed-industries/gpui (the `--zed` fallback and `vendor-zed.py` are
  gone); `apply-patches.sh` checks `upstream/` against its checksums; `sync-fork.sh`, `patch-drift.sh` and the weekly
  drift job target zed-industries/gpui; manifest twins live in `patches/gpui/` ([upstream.md](docs/upstream.md)).

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `scripts/backdrop-demo.rs` (the Windows backdrop check) awaits the window task `open_window` returns since 0.7.
- Docs: `material.md` split, its renderer layout now in [material-layout.md](docs/material-layout.md).

## [0.7.0] - 2026-12-08

The layout and app-shell line: GPUI synced to gpui-pre 0.3.16 (Zed `344bcda`), AccessKit 0.25, windows opened
asynchronously, the layout and app-shell buildout in `parallax-widgets` and the facade, and the whole Lucide icon set
(`parallax-icons`). A breaking line (0.6.3 was prepared but never published: its changes ship here): see
docs/migrations/0.7.md.

Fork `parallax-gpui*` revision 8 of 0.3.16 (`0.3.16-parallax.8`).

### Added

- Fork patch 0169 (revision 8): glass cut from a drawn shape, with shadow and light. `BackdropMaterial` gains `shadow`,
  `light_x`, `light_y` and `shape`; `BackdropShape::from_coverage` builds a signed distance field from a coverage mask
  and `Window::paint_backdrop_shape` paints glass cut from it. The wgpu renderers draw all three; Metal and HLSL carry
  the row and do not read it yet; every renderer draws the contact line `edge` drives ([material.md](docs/material.md)).
- parallax-widgets: the generic slider and switch are `ElasticSlider` and `ElasticSwitch` (the OS looks keep `Slider`
  and `Switch`): the knob follows the finger, stretches with speed and springs home. Every size and feel is a field
  with a derived default (`ElasticBase`/`ElasticMetrics`/`ElasticTuning`, `SwitchBase`/`SwitchMetrics`/`SwitchTuning`);
  the theme carries them as `theme.parts.elastic_slider` and `theme.parts.elastic_switch`, and an instance's
  `.metrics(..)` / `.tuning(..)` win ([hackable-widgets.md](docs/hackable-widgets.md)).
- parallax-widgets: the generic button, `ElasticButton` (`widgets::button::elastic`), with `ButtonBase`, `ButtonMetrics`
  and `ButtonTuning` fields and `theme.parts.elastic_button`; one size in every phase, a fixed icon slot and label box.
- parallax-icons (`parallax::icons`): the whole Lucide set (2177 icons at Lucide 1.89.0, 2512 names with Lucide's
  aliases and Parallax's own names), generated from Lucide's files by `parallax-icons-gen` (`scripts/lucide-fetch.sh`
  then one run per new Lucide tag; `ICONS`, `ALIASES`, `LUCIDE_TAG`, `svg_paths`), as path data on a 24 grid drawn by
  GPUI: `icon("search")`, `IconStyle` (every number a field: instance over `theme.parts.icons` over default), `IconSet`
  to override or add icons by path data or SVG, and morph pairs (`Icon::morph`). Lucide is ISC-licensed and credited in
  `NOTICE` and `third_party/lucide`.
- parallax-widgets: `on_touch_pointer`, `TouchHold` and `TouchPointer`: a widget follows a won finger drag as a
  pointer's press, moves and release, the wiring every elastic widget uses ([touch-drag.md](docs/touch-drag.md)).
- parallax-widgets: the generic (elastic) widget set, about 50 widgets with no fixed look, every size and feel a
  field over the theme: choice (checkbox, radio group, segmented control, button group, split button, spin button),
  text (text field, search bar), lists (select, select list, combobox), pickers (calendar, date and time fields, date
  picker, time dial, colour picker), containers (card, avatar, list, expander, scroll view, virtual list, carousel,
  pull to refresh, swipe actions), feedback (spinner, progress bar and ring, level bar, skeleton, badge, banner, toast,
  tooltip) and overlays (popover, menu, dialog, tabs, tab bar, app bars, drawer, floating toolbar), each with a harness
  subject.
- The dev widget harness (`cargo run -p widget-harness`): a subject registry (one file and one line per widget), the
  slider, switch, button, icons, glass and review pages, scrubbable timelines and an alignment report
  ([widget-harness.md](docs/widget-harness.md)).
- Fork patch 0109 extended (revision 12): `aria_labelled_by(id)` and `aria_described_by(id)`, resolved through the
  same `accessibility_id` table as `aria_controls`, to AccessKit's `labelled_by` / `described_by`; the web semantics
  DOM writes them as `aria-labelledby` / `aria-describedby` ([widgets-a11y-props.md](docs/widgets-a11y-props.md)).
- parallax-widgets forms: `FormRow::field(label, control)` for a `FormControl` (the generic and elastic text field):
  the row's visible label names the control and its help line or error describes it on the control's own node
  (`FormLink`), the field turns red with the row's error and keeps no empty helper room under it. The form is a
  `Role::Form` landmark; `FormRow::new` keeps any element, its group now labelled and described by the same
  relations ([widgets-form.md](docs/widgets-form.md)).
- parallax-widgets: `.invalid(bool)` (the error look with no message) and `.reserve_helper(bool)` on the generic
  `TextField` and `ElasticField`.
- parallax-widgets: `Scaffold` (theme ground and base text, safe-area and keyboard insets, app bar, scrolling or
  `.fixed()` body, bottom bar, drawer opened by the menu button or an edge swipe, tap outside to dismiss on touch),
  `ScaffoldTokens` (`theme.layout.scaffold`) and `WindowChrome` for client-drawn title bars
  ([widgets-scaffold.md](docs/widgets-scaffold.md)).
- parallax: `parallax::app("Hello", Hello::new)` and `parallax::android_app!`, the ten-line app on every target; on the
  web it loads Geist Regular (SIL OFL 1.1, so the facade's licence is `Apache-2.0 AND OFL-1.1`) as the fallback UI
  font ([facade-app.md](docs/facade-app.md)).
- parallax-widgets: `ZoomView` and `ZoomTuning`, pinch, double tap and Ctrl/Cmd + wheel zoom ported from Flutter's
  `InteractiveViewer` ([widgets-zoom.md](docs/widgets-zoom.md)).
- parallax-platform: `DeviceInput` and `behaviour::device_behaviour()`, the behaviour row with its `primary_input`
  probed from the device once at start (a touch screen on Windows and Linux, any coarse pointer on the web).
- parallax-platform: `PrimaryInput` (touch or fine pointer) per behaviour row, picking Flutter's `VisualDensity`
  for the spacing steps ([widgets-space.md](docs/widgets-space.md)).
- parallax-widgets: semantic typography, `Heading`, `Text`, `Prose`, `TextKind` and `Numerals`, sized from the
  theme's type ramp ([widgets-type-and-material.md](docs/widgets-type-and-material.md)).
- parallax-widgets: spacing tokens, `Space` and `SpaceTokens` (`theme.space`), derived from the base numbers and the
  device's density ([widgets-space.md](docs/widgets-space.md)).
- parallax-widgets: size classes (`SizeClass`, `AvailableWidth`, `SizeClassLayout`) and the adaptive overlay table
  (`OverlayPresentation`, `OverlaySurface`, `set_native_overlay_presenter`): select, combobox and dropdown menu lists
  open as a popover, a sheet or the OS menu by size class; parallax-native-ui fills the OS menu
  ([widgets-adaptive.md](docs/widgets-adaptive.md)).
- parallax-widgets: value-in, closure-out builders for the generic widgets (`Switch::new("big", self.big)
  .on_change(..)`): slider, switch, text field, search bar, lists, tabs, tab bar, menu, button group, carousel and
  date picker take the app's value and report changes ([widgets-generic.md](docs/widgets-generic.md)).
- parallax-widgets: `ContextMenu` lifts a preview of its target on a touch long press (`PreviewOn`,
  `MenuPreviewTokens`; [widgets-menu-preview.md](docs/widgets-menu-preview.md)).
- iOS status-bar tap (fork patch 0171, revision 11): `ScrollView`, `VirtualList` and `ElasticScroll` scroll to the
  top; `.scrolls_to_top(false)` opts out ([widgets-scroll-view.md](docs/widgets-scroll-view.md)).
- parallax-motion: `animated_layout` (`AnimatedLayoutExt`, in the prelude) springs every child of a parent to its
  new place; list rows use it. `AppBar::flexible_title(FlexibleTitle)`: a title that scales into the toolbar as the
  content scrolls.
- parallax-widgets: layout containers `VStack`, `HStack`, `Stack`, `Cluster`, `Section`, `Spacer`, `Divider` and
  `Split` (a draggable two-pane split), spaced by `Space` steps ([widgets-layout.md](docs/widgets-layout.md)).
- parallax-widgets: surface tiers (`SurfaceTier`, `SurfaceTokens`, `theme.surfaces`, `Theme::colors_on`): cards,
  sheets, dialogs, popovers and the drawer step a Material 3 tone up, and the controls inside resolve their colours
  against their tier; `Theme::resolve` works the tiers out once ([widgets-surface.md](docs/widgets-surface.md)).
- parallax-widgets: `Form`, `FormRow` and `FormControl`: labels beside or above controls by the form's size class,
  on a shared first baseline ([widgets-form.md](docs/widgets-form.md)).
- parallax-widgets: fluid sizing (`Width::{Hug, Fill, Fixed}`, `.sizing(..)`, `.max_w(..)`) with shrink guards, and
  Capsize-trimmed baselines so labels and controls share a first baseline ([widgets-fluid.md](docs/widgets-fluid.md)).
- parallax-widgets: `AutoGrid`, as many equal columns as its width holds ([widgets-grid.md](docs/widgets-grid.md)).
- parallax-widgets: `NavigationShell` (`NavigationDestination`): a tab bar, rail or sidebar by size class, after
  Flutter's `AdaptiveScaffold` ([widgets-navigation-shell.md](docs/widgets-navigation-shell.md)).
- parallax-widgets: the layout inspector in debug builds (Ctrl/Cmd+Shift+I, Alt+Shift+I on the web) on GPUI's own:
  padding, gaps, overflowing children, baselines, small tap targets and low contrast ([inspector.md](docs/inspector.md)).
- parallax: `parallax::app_fixed` and `android_app_fixed!` (`AppBody`), `parallax::app` with a fixed body for a
  `NavigationShell`, `Split` or other full-height root ([facade-app.md](docs/facade-app.md)).
- parallax-widgets: `.scrollbar(Scrollbars)` on the generic `ElasticScroll` and `ElasticVirtualList` (`Auto` keeps
  the fading overlay thumb; `Hover`, `Always`, `Hidden`) and on `Scaffold`, passed to its scrolling body
  ([widgets-scrollbar.md](docs/widgets-scrollbar.md)).
- parallax-widgets: the generic `Button` takes `.size(ControlSize)` (the themed `Button`'s sizes); small and large
  derive from the theme's control-size table, medium is unchanged, `.metrics(..)` still wins
  ([widgets-generic.md](docs/widgets-generic.md)).
- parallax-widgets: the generic (elastic) `Button`'s tap area is at least the theme's `size.min_touch_target` on each
  axis, the drawn button centred in it, taking layout room as the themed `Button`'s.

### Changed

- GPUI synced to gpui-pre 0.3.16, Zed `344bcda` (2026-12-06), fork `0.3.16-parallax.8`
  ([compatibility.md](docs/compatibility.md)). Toolchain unchanged (1.100.0). Upstream changes apps see:
  `App::open_window` returns a task (Zed `2593960`), AccessKit 0.25 (`accesskit` 0.25.2, `accesskit_consumer` 0.39.3),
  the Direct3D 11 renderer is its own crate (`parallax-gpui-d3d11`, Zed `9ad6cc9`), and `gpui-pre-zlog`, `-ztracing`
  and `-collections` are gone. Patches refreshed for it: 0003, 0008, 0014, 0021, 0039, 0042, 0047, 0056-0058, 0071,
  0073, 0079, 0081, 0090, 0093, 0095, 0150, 0151, 0153-0156, 0158, 0160-0163, 0168, 0169; none dropped. The
  renderer halves of the Windows patches moved into gpui_d3d11. Migration below.
- AccessKit fork crates on AccessKit 0.25: `parallax-accesskit-macos` 0.27.3, `-windows` 0.35.3, `-unix` 0.24.2,
  `-atspi-common` 0.21.2. AccessKit patches 0009 (#782) and 0013 (#788) dropped (AccessKit ships them); 0016 keeps
  only #821's test ([accesskit-fork-crates.md](docs/accesskit-fork-crates.md)).
- parallax-android's AccessKit adapter follows `accesskit_android` 0.9.1 and parallax-ios's `accesskit_ios` 0.3.0:
  iOS takes the `html_id` as the `accessibilityIdentifier` before the author id (AccessKit #776) and answers
  `accessibilityHitTest:withEvent:` (#888).
- `parallax::app` / `app_fixed`, the examples and the plugin template open their window asynchronously and log a
  failure when it lands; Android warns about an Activity left without a window after the open task has run.
- A touch long press on a `ContextMenu` now lifts a preview by default (`PreviewOn::Touch`); a right click still
  opens the plain menu.
- The elastic widgets fill their column by default (`Width::Fill`) instead of a fixed 300 px; switches and
  checkboxes with a label fill, without one they hug. `.width(px)` still fixes a width. Migration below.
- The generic `Button` is label-only by default: no icon and no icon slot; `.icon(..)` adds one.
- Scroll views (`ScrollView`, `ElasticScroll`, pull to refresh) compete for vertical touch drags, so a horizontal
  control inside them keeps its own drag.
- `OverlayPresentation`, `OverlaySurface`, `PreviewOn`, `TextKind` (parallax-widgets) and `PrimaryInput`
  (parallax-platform) are `#[non_exhaustive]`, so new variants can come in a patch release. Migration: a `match` on
  one outside its crate needs a `_ =>` arm.
- `BackdropMaterial::glass()` has a 0 bezel: a flat sheet with a bright edge instead of a lens.
- The docs site's homepage is the new design, with a Motion section and live generic widgets as Parallax islands;
  the guide's live widget demos use the generic widgets in the docs theme.
- The docs site: every page ends with a small "last updated / raise an issue" stamp, and the guide has pages for web
  islands, hackable widgets and icons.
- Fork patch 0151: native software GPUs on wgpu (`DeviceType::Cpu`: lavapipe, SwiftShader, llvmpipe, the Android
  emulator's GL on SwiftShader) report `GpuTier::None`, so backdrop materials draw their solid fallback there
  instead of blur, which cost the emulator 0.6-2.5 s a frame under a full-height frosted sheet
  ([material.md](docs/material.md)). Browsers keep their tier (a software WebGL2 still blurs), hardware GL still
  blurs, and WARP on Direct3D 11 is unchanged.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- Text measured for min-content (a flex item's `min-width: auto`, a grid `min-content` track) is as wide as its widest
  word, as in CSS; GPUI measured it unwrapped, so text in a crowded row never shrank (fork patch 0173, revision 4).
- parallax-widgets: `Text` in a narrow row wraps between words; it set `min_w_0` and broke inside words, one letter
  per line. It no longer sets `min_w_0` (add it, or `.truncate()`, to let it shrink further).
- Linux, Android and the web: a variable font (one file for every weight) draws bold, and any other weight, at the
  weight asked for; it drew and measured at its default weight (fork patch 0172, revision 2).
- A scroll view keeps an offset set while its children lay out (`ScrollHandle::set_offset` during prepaint); fork
  patch 0111's reveal wrote the old offset back over it (revision 2).
- A touch tap presses and releases the elastic widgets (button, slider, switch, toast, checkbox, radio, segmented,
  pickers, containers) in one go; it no longer takes a second tap.
- A finger drag reaches the elastic slider, switch, toast swipe, carousel, swipe actions, scroll view, pull to refresh,
  time dial and colour picker: each competes for the touch drag on its axis ([touch-drag.md](docs/touch-drag.md)).
- Web: a clicked window is active for that same pointerdown, a touch's first tap included (fork patch 0166,
  revision 9).
- A finger drag reaches a widget inside another that follows the finger: a horizontal slider, switch or text field in
  an elastic scroll view or pull to refresh, a vertical slider in a carousel. Every element under the touch competes
  for the drag on its own axis and the axis the finger moves along picks the winner, the innermost of each kind first,
  as in Flutter's gesture arena (fork patch 0170, revision 10; [touch-drag.md](docs/touch-drag.md)). A listener of
  `TouchDragEvent` that competes now hears drags of other kinds win: it checks the kind in
  `TouchDragStart::PastSlop(kind)`.
- An elastic select, combobox list or elastic tooltip inside a sheet or dialog draws over it (they drew under its
  surface: an empty gap).
- Split: a tap on the divider leaves no drag pending; a mouse released outside the window ends the drag.
- Identical headings (one call site, one parent) get distinct accessibility ids; each `Section`'s title takes the
  app's call site.
- The scaffold's title bar keeps its press state per scaffold (keyed by the scaffold's id).
- `SizeClassLayout` (and `Form`, `AutoGrid` on it) draws its first, unmeasured frame invisible, and shrinks below a
  wide child in a narrower flex row, so a form in a narrow pane never shows or keeps its wide layout.
- `Section`, `Form` and `Prose` take `.tier(SurfaceTier)`: their muted, help and body text keep contrast in a card or
  sheet.
- A disabled row in a select's native menu cannot be picked.
- parallax-widgets: a `Carousel` under a parent with no definite height is as tall as its pages; it was 0 px, so only
  its dots showed ([widgets-expander-carousel.md](docs/widgets-expander-carousel.md)).
- parallax-widgets: an `ElasticProgress` bar and ring over one state are two accessibility nodes. They shared one
  element id, so a debug build panicked on the duplicate node (on the web, every later island of the page stopped
  opening) and a release build dropped the second.

### Migration

- Opening a window directly with GPUI: `cx.open_window(..)` returns a `Task<Result<WindowHandle<V>>>`. Detach it
  (`.detach_and_log_err(cx)`, in `parallax::prelude`) or await it in `cx.spawn`; dropping it cancels the window. The
  root-view closure is `FnOnce + 'static`, so move what it uses into it (`move |window, cx| ..`).
  [migrations/0.7.md](docs/migrations/0.7.md).
- Code that uses AccessKit types (`parallax::gpui::accesskit`, or your own `accesskit` dependency, now 0.25):
  `accesskit::Tree` is `TreeInfo`; `accesskit_consumer` 0.39's `Node` is `NodeRef` and its `NodeId` `FullNodeId`.
- `ScrollModel` (new in this line) gained `scrollbar` and `inside` during it: build one with `ScrollModel::new`.
- To keep an elastic widget at its old 300 px: `.width(300.)` on it, or `.max_w(300.)` to fill up to 300 px
  ([widgets-fluid.md](docs/widgets-fluid.md)).

## [0.6.2] - 2026-12-04

### Added

- Web islands: the browser runs any number of GPUI windows on one page, each on its own canvas; a window out of view
  draws no frames and reports hidden and inactive, and `active_window` follows focus (fork patches 0164–0167,
  revision 6). `parallax::web::window_canvas(handle)` returns a window's canvas to place in the page,
  `gpui_web::window_id_of(canvas)` its window id. The docs site's demos are `<parallax-island demo="id">` elements
  (`docs/islands.js`): mounted as they come within 120 px of the viewport, at most 8 windows at once (the page's
  `<meta name="parallax-islands">` sets both), `data-look` / `data-appearance` passed through; the "Run the live
  demo" button is gone ([web-islands.md](docs/web-islands.md)).
- parallax-widgets: `Theme::set_for_window` / `Theme::clear_for_window`: a window may have its own theme over the
  app's, and `cx.theme()` reads the window being drawn first (fork patch 0168, `App::updating_window`, revision 7).
  The site's islands each show their own look.
- parallax-web: `DomIds`, `Env::for_window` and `SemanticsTextEditingStrategy::for_window`: a window's semantics
  element ids name it (`px-<window>-semantic-node-<node>`), unique on a page of many windows.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `parallax-gpui-web`: a failed graphics start still runs the launch callback, so the app sees `GraphicsUnavailable`
  instead of never launching. `WebWindowError::AlreadyOpen` and `ReopeningUnsupported` are no longer returned (kept,
  documented as such). Native-view DOM ids name their window (`gpui-native-view-<window>-<n>`).

### Deprecated

- parallax-web (doc-hidden semantics module): `NODE_ID_PREFIX`, `get_id_attribute` and `EDITING_ELEMENT_ID` name no
  window; use `DomIds`.

### Changed

- The website (no crate changes): the homepage follows the owner's design again, its canvas hero (logos folding into
  the mark, the camera swinging to the copies at depth) and motion ported as plain JS, on native scroll; three live
  Parallax islands below the fold (a settings card the platform cards re-skin per look, the "Write it once" sample
  running, and glass, motion and new widgets in tabs); the docs pages share its motion, quieter, with heading links
  ([site.md](docs/site.md)).

## [0.6.1] - 2026-12-04

A patch on the 0.6 line, additions and fixes only (`scripts/semver-check.sh` against 0.6.0: no break): Apple, GNOME
and Android looks measured against the OS, new widgets, and the first release of the plugin `parallax-3d`.

Fork `parallax-gpui*` revision 5, unchanged from 0.6.0.

Fresh install, headless, outside the repo (Linux): `cargo install cargo-parallax --version 0.6.1`, then
[new-app.md](docs/new-app.md)'s app on `parallax = "0.6.1"`, a `cargo parallax new --plugin` crate and a crate using
`parallax-3d` each build for the host and pass `cargo check --target wasm32-unknown-unknown`; no lock file has a path
dependency.

### Added

- `parallax-widgets`: `ButtonGroup` (Material 3 Expressive, ported from Compose's `ButtonGroup`): `Standard` (a
  pressed item grows 15 % into its neighbours) or `Connected` (joined, corners by position, the chosen item fully
  round); items are `SegmentItem`s, the segmented control's; `ButtonGroupSelection` `None`, `Single` or `Multiple`;
  React Aria's toolbar and radio group keys and roles; the press on `motion.fast_spatial`; `theme.styles.button_group`.
- `parallax-widgets`: `FloatingToolbar` (Compose's `HorizontalFloatingToolbar` and `VerticalFloatingToolbar` with a
  FAB): a pill of buttons, touching, that collapses into the FAB beside it (`Expansion`, in its own `expansion`
  module) on `motion.fast_spatial`, toolbar keys; `theme.styles.floating_toolbar`.
- `parallax-widgets`: `TabBarLayout` and `TabBar::layout`: `WideRail(Expansion)` is Compose's `WideNavigationRail`
  (96 collapsed, 220 expanded with labels beside icons, the width animating on `TabBarMotion::rail`);
  `TabBar::header`, `TabBarPart::Header`, `NavMetrics::wide_rail_width` and `wide_rail_expanded_width`.
- `parallax-widgets`: `SpinnerLook::Morph`, Material 3 Expressive's loading indicator (ported from androidx): a shape
  morphing through seven rounded polygons as it turns, or with a value a circle morphing into a soft burst; and
  `Spinner::contained` with `SpinnerPart::Container`, a round container behind any look (`ContainedLoadingIndicator`).
- `parallax-3d`, a new plugin: `Viewport3d` shows what a wgpu `Renderer` draws (`init`, `resize`, `render`), in a
  native-view surface of its own on Wayland, Windows, macOS, iOS, Android and the web, in step with GPUI's frames;
  `LitCube`, a lit turning cube ported from wgpu's examples. Nothing GPUI draws blends over the 3D
  ([plugin-3d.md](docs/plugin-3d.md)).
- `parallax::android::gpu_backends()`: the device's GPU backends in order (GL first on emulators), for an app's own
  wgpu renderer beside GPUI's.
- `parallax-widgets`: `TabBarShape` and `NavMetrics::tab_bar_shape`: a bottom `TabBar` is `Docked` (as before, the
  default) or `Floating { margin, item_width, inset }`, a capsule as wide as its items (iOS 26's bar).
- `parallax-widgets`: `ButtonVariant::Elevated`, `ButtonVariant::Fab` (a floating action button) and
  `ButtonVariant::Chip` (assist, filter, input and suggestion chips; `selected` fills it), each a colour row every
  look gets and styles in its sheet.
- `parallax-widgets`: `BottomAppBar` (Compose's and Flutter's): icon actions from the start, a floating action button
  at the end, the bottom safe area below the bar's height (the `Root` part is the bar), a toolbar node;
  `theme.styles.bottom_app_bar`.
- `parallax-widgets`: `LevelBar` (GtkLevelBar): a value as one fill or discrete blocks, coloured by the offset
  topping it (`DEFAULT_OFFSETS` low, high, full); a meter for screen readers; `theme.styles.level_bar`.
- `parallax-widgets`: `Banner` (AdwBanner): a title and an optional button sliding in with `revealed`; a polite
  status region; `theme.styles.banner`.
- `parallax-widgets`: `Expander` (AdwExpanderRow): a header button with a turning arrow, content revealed below,
  an optional enable switch; one `Disclosure` state and its table; `theme.styles.expander`.
- `parallax-widgets`: `SplitButton` (AdwSplitButton): a main action joined with an arrow opening a menu
  (`MenuBuilder`); a group of two buttons, the arrow with a menu popup; `SplitButtonPart::Joint` rounds the joined
  edges in either direction; `theme.styles.split_button`.
- `parallax-widgets`: `SpinButton` and `SpinButtonState` (GtkSpinButton): a number typed or stepped with − and +,
  React Aria's number field stepping (from the typed text, to the last whole step under an off-grid maximum), GTK's
  wrap and digits, the spin button keys, the spin button node on the focused entry; `theme.styles.spin_button`.
- `parallax-widgets`: `Carousel`, `CarouselDots` and `CarouselState` (AdwCarousel): pages swiped or dragged one at a
  time, snapping on a spring by Flutter's `PageScrollPhysics`, a mouse drag past a 2 px slop, Left/Right/Home/End,
  pages out of view at rest not built (no tab stops), dots following the position; `theme.styles.carousel`.
- `parallax-widgets`: `TimeDial`, `TimeDialState` and `DialMode` (Flutter's Material 3 time picker dial): hour and
  minute toggles, AM/PM, a clock face picked by tap (minutes round to five) or drag, a 24-hour inner ring, the hour
  pick moving on to the minutes, arrow (mirrored right to left), Home/End, Page Up/Down, Enter and Space keys, a
  slider node per mode, the hand turning on `motion.dial`, `set_time` and `set_mode` given a transition;
  `theme.styles.time_dial`.
- `examples/widgets`: the Catalogue's `time` page, the dial at 09:30 on a 12-hour clock (`m3-time`).
- `parallax-widgets`: `NavigationDrawer` and `NavigationDrawerItem` (Material 3's navigation drawer content):
  destinations with icon, label and badge text, section headlines and dividers, the selected pill, Up/Down/Home/End
  moving focus and Enter/Space selecting, a navigation landmark of tab lists (each headline a group with its own
  list); shown modally in a `Dialog` sheet from the start edge; `theme.styles.navigation_drawer`.
- `parallax-widgets`: `SearchBar` (Material 3's search bar): a pill around the app's `TextField` (drawn borderless),
  a drawn magnifier that focuses it, trailing elements, `on_submit` with the query, the field read as a search box;
  `theme.styles.search_bar`. No suggestions view yet.
- `parallax-widgets`: `MotionTokens::fast_spatial` (a press or toggle's shape change; Matter: Compose's FastSpatial
  spring 0.6 / 800) and `MotionTokens::dial` (a time dial's hand; Flutter's 200 ms `standardEasing`).
- `parallax-widgets`: `MotionTokens::dialog`: a dialog's or sheet's open and close, apart from popups' (`None`, the
  default, keeps `open` and `close`).
- `examples/widgets`: `--page <name>` opens one catalogue page (the GTK reference app's twin) in place of the tabs.
- `parallax-presets`: every look but the neutral one gives the split button's separator its border colour and the
  carousel its control corners (the other new widgets take their defaults and the look's button sheet); Donux draws
  the expander row as a boxed-list row.

### Changed

- `parallax-presets`: the Matter look is measured from Compose Material 3 (1.5.0) on the Android emulator: with no
  OS accent it draws Compose's baseline scheme (`ColorLightTokens`/`ColorDarkTokens`) instead of one generated from
  the baseline seed; buttons, chips, FABs, switches, sliders, cards, menus, dialogs, sheets, the navigation bar and
  list rows take the measured sizes and colours, and the switch and sheet the springs fitted to Compose's recorded
  motion; a held button no longer morphs its corner ([looks-matter.md](docs/looks-matter.md)). It also styles
  the button group, split button, floating toolbar, contained loading indicator, carousel, search bar, navigation
  drawer, bottom app bar, snackbar and time dial as measured ([looks-matter-expressive.md](docs/looks-matter-expressive.md)).
- `parallax-widgets`: a contained `Spinner`'s shape defaults to the `Container` part's text colour.
- `parallax-widgets`: `FloatingToolbar` puts no gap between its buttons, as Compose's centred row (measured 160 wide
  for three).
- `parallax-widgets`: a `Button` with only an icon is a square of its control height (an icon button).
- `parallax-presets`: the Donux (GNOME) look is measured from GNOME 51's own widgets (GTK 4.24.2, libadwaita
  1.10.0): buttons radius 9 with bold labels and GNOME's hover and press fills, the 46 × 26 switch, 20 check boxes
  and radios, 8 progress and level bars, 54 list rows, the 46 header bar, popovers and menus radius 15, the 300 wide
  alert, GNOME's scrim, toast and banner colours, the type ramp and libadwaita's springs
  ([looks-donux.md](docs/looks-donux.md)).
- `parallax-presets`: the liquid27 (iOS 27) and laptop-liquid27 (macOS 27) looks are measured from the OS's own
  controls: sizes, colours, corners, glass and motion ([looks-liquid27.md](docs/looks-liquid27.md),
  [looks-laptop-liquid27.md](docs/looks-laptop-liquid27.md)). liquid27's tab bar is the floating glass capsule.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `scripts/presets-checks.sh`: a crop one app draws empty fails as a row instead of crashing shot-diff.
- `parallax-widgets`: a `Slider` whose look cuts the track with a gap (`parts.track.gap`) now paints the track pieces
  with the `SliderPart::Track` style's fill, as an uncut track does.
- `TextField` retargeted its outline and error motions on every render, so they never came to rest and a window
  showing a field drew frames forever while idle. It now retargets them only when the target changes.
- `parallax-widgets`: a `Switch` thumb wider than the track's inside height stays inside the track.
- `examples/native-view`: no abort on macOS at launch or on a press over the native view.

## [0.6.0] - 2026-12-04

The Phase 10 line: OS looks (`parallax-presets`: Matter, liquid27, laptop-liquid27, Doors11, Donux), backdrop
materials and glass behaviours, continuous corners, HDR output and images, widget parts and the Gate 10
harness. A breaking line (0.5.0 was never published: its changes ship here): see docs/migrations/0.6.md.

Fork `parallax-gpui*` revision 5 (`0.3.16-parallax.0.zed.20261203.5.g0ad6d70`).

### Added

- `parallax-presets`: the Doors11 look (Windows 11): `Look::Doors11.theme_dynamic` (accent and high contrast), `doors11::on_mica`, `elevation_border`, `text_field_sides`; see [looks-doors11.md](docs/looks-doors11.md).
- HDR (fork patch 0160, docs/hdr.md): `WindowOptions::dynamic_range` (`DynamicRange::Standard` by default, or
  `High`) opts a window into a float surface. `Background::brightness(f32)` makes a fill brighter than white
  (linear light, 1.0 by default; an SDR window clamps it). `Window::hdr_headroom()` says how far past white the
  window can show now. Metal draws `High` windows to an `RGBA16Float` extended sRGB EDR layer on macOS and iOS, with
  headroom from the screen. Test support: `TestWindow::set_display_headroom`,
  `MetalRenderer::new_headless_with_range` and `render_scene_to_rgba_f32`.
- HDR on wgpu and Direct3D 11 (fork patches 0161 and 0163, docs/hdr.md): `High` windows draw to `Rgba16Float` in extended sRGB
  on Vulkan (Linux, Android), Metal-via-wgpu and WebGPU (`toneMapping: "extended"`), or to scRGB through a final
  decode pass; Direct3D 11 to an `R16G16B16A16_FLOAT` scRGB swap chain. GL and WebGL2 stay SDR. Headroom from
  wgpu's display info, Android's `Display.getHdrSdrRatio` (API 34+), the web's `(dynamic-range: high)` (2.0) and
  DXGI's peak over SDR white. `WgpuSurfaceConfig` gains `dynamic_range`; test support:
  `WgpuHeadlessRenderer::new_with_range` and `render_scene_to_rgba_f32`. wgpu's fills now scale by
  `brightness^(1/2.2)` like Metal's and Direct3D's (patch 0160 scaled the encoded colour by `brightness`).
- `Look::Donux` (docs/looks-donux.md): GNOME's look as solid theme data: libadwaita's published colours (light, dark, high contrast), the
  nine accents (`Look::theme_dynamic` takes the portal's), Adwaita Sans with fallbacks, radii, sheets and ease-out-cubic motion. Values
  without a public source are `// measure:` constants.
- `Look::Matter` (docs/looks-matter.md): Android's newest look, Material 3 Expressive, as theme data: an HCT colour scheme from a seed
  (the OS accent through `Look::theme_dynamic`, else the baseline seed), Compose's type ramp, sizes, shapes, parts and motion scheme.
- Gate 10's reference apps for every look (docs/refapps.md): `refapps/swiftui` (iOS and macOS), `refapps/winui`
  (WinUI 3) and `refapps/gtk` (GTK 4 + libadwaita) show the Gallery's rows under its ids, as `refapps/compose` does.
  `ParallaxActivity` reads the launch extras `look` and `appearance` (`am start --es look liquid27`) and
  `parallax::android::launch_args()` gives them to the app as `--look` / `--appearance`. presets-checks gains text
  masks, crop scaling for iOS, Windows and macOS, `--ref swiftui|winui|gtk` and `--test`.
- CI rows: the Windows accent changed live under the widgets demo (`scripts/system-colors-windows-check.sh`) and the
  motion demo's Glass screen on WebGL2 in Firefox (`scripts/web-glass-check.sh`).
- HDR images (fork patch 0162, docs/hdr-images.md): decoding finds HDR files by their bytes (a PNG with a PQ, HLG or
  linear `cICP`, an AVIF, a JPEG with an Ultra HDR gain map, OpenEXR, Radiance HDR) and `img()` paints them tone
  mapped to the window's headroom: highlights past white on an HDR window, rolled off onto white on an SDR one.
  AVIF now decodes (SDR too). New: `HdrImage` (`from_linear`, `render`, `size`), `RenderImage::from_hdr` and
  `hdr()`, `HeadroomStep`, `tone_map` (the BT.2390 EETF). 8-bit images keep today's atlas.
- `parallax-presets` (plugin crate, docs/looks.md): `Look { Neutral, Matter, Liquid27, LaptopLiquid27, Doors11, Donux }` and
  `Look::theme(appearance, behaviour)`. Every look returns the neutral theme until its port lands; the widgets demo's
  `--look` takes its names.
- `parallax-presets`: the liquid27 look (iOS 27, docs/looks-liquid27.md): UIKit's colours, Dynamic Type, Flutter's cupertino sizes, static glass rows from the owner's glass shader (private) for bars, sheets, menus, toasts and the control lens, a theme sheet for buttons, switch, slider and segmented control, and SwiftUI-style springs. Alerts, menus and popovers use continuous corners. The crate is now `Apache-2.0 AND BSD-3-Clause AND MIT` (ships `LICENSE-FLUTTER`, `LICENSE-FRAMEWORK7`).
- `parallax-presets`: the laptop-liquid27 look (docs/looks-laptop-liquid27.md): palette, type ramp, desktop sizes, glass rows,
  continuous corners, focus ring, popover arrow, stepper and the theme sheet; values from macos_ui (MIT, `LICENSE-MACOS-UI`).
- parallax-widgets glass behaviours (docs/widgets-glass.md): `GlassTokens` on `MaterialTokens::glass` (merge radius,
  glow, morph, sheet material at the largest detent, scroll-edge fade, indicator stretch; every default keeps today's
  drawing) and `GlassGroup`, a container whose glass children merge. A button, toggle or segmented thumb whose part
  styles give it a backdrop lights from within at the press point with the owner's tap and held curves; popovers and
  menus morph out of their trigger, a bottom sheet blends its material between detents, an app bar's blur fades toward
  its scroll edge, and the tabs' and segmented control's indicator stretches by its velocity, each when the look sets
  its token. Frames are asked for only while light or motion shows. A bottom `TabBar` fades its blur too, with
  `TabBar::scrolls_under(&ScrollHandle)` (or `hide_on_scroll`) naming the content under it.
- parallax-motion `arrive` (docs/motion-arrive.md): `Arrive::frame(k, origin)` and `settle(k)`, glass swelling in by its
  optics instead of fading, from the owner's glass shader. A glass `Toast` and a centred glass `Dialog` arrive by it.
- liquid27 and laptop-liquid27 set their glass behaviours: merge 9, glow and morph on both; the indicator stretch, the
  bars' edge fade and a denser sheet at the large detent on liquid27.
- parallax-widgets parts (docs/widgets-parts.md): `Theme::parts` (`PartTokens`, every default keeps today's look) with tokens
  and part names for ink, press morph, switch thumb, check draw-in, track gap and stops, floating label, menu origin,
  focus ring offset, popover arrow, nested thumb, selection pill and scrollbar arrows; `Button` draws Flutter's
  `InkRipple` and a state layer when `parts.ink` is set; wrappers `Stroke` (gradient border) and `SideBorders`
  (per-side width and colour). The other parts are names only so far.
- parallax-widgets parts now render: press morph (`ButtonMotion::press`, `SegmentedMotion::press`), switch thumb size per
  state (width × height) and `ThumbIcon`, check draw-in, slider and progress track gap (`progress_gap`), stop dots, value
  label, thicker indicator, bar thumb (`track.thumb_width`) and nested thumb; ink and its state layer on segmented
  segments, list rows, menu items, tabs, tab bar items and select options (docs/widgets-parts.md).
- parallax-widgets parts now draw (docs/widgets-parts.md): G8 floating label and notch on `TextField`; G9 menus, popovers
  and select lists growing from the anchor (`MenuOpen`); G21 the focus ring outside the border with `RingTokens::offset`
  and `width`, animated in with `animate`; G22 `parts.stepper` (`StepperTokens`) and `FieldPart::Stepper` on time and date
  fields; G23 the popover arrow; G27 the selection pill in list, menu and select rows; G28 scrollbar arrows. Each keeps
  today's look until a theme sets it. `SegmentLabel` gains `Increment` and `Decrement` (the stepper's button names).
- Backdrop materials (fork patch 0150, docs/material.md): `div().backdrop(BackdropMaterial::glass())` draws glass or
  frost from what is behind an element, under its background. `BackdropMaterial` has `glass()`, `clear()` and
  `frosted(radius)` plus `const fn` setters, with rows from the owner's glass shader (private). How much draws comes
  from one table, `tier(gpu, reduce_transparency, cap)` → `MaterialTier { Solid, Blur, Full }`. Its inputs are
  `Window::material_tier()`, `App::set_material_tier_cap` and `PlatformWindow::gpu_tier()`. The Solid tier draws
  the material's fallback colour. Renderers draw Solid only until their backend patches land.
- wgpu draws backdrop materials (fork patch 0151, docs/material-wgpu.md) on Linux, Android and the web: the full
  glass (refraction, dispersion, rim light, frost, tint, saturation, luminosity, grain) on Vulkan and WebGPU, frost
  and tint on GL and WebGL2. Each batch captures only its backdrops' reach, blurs through a shared pyramid, and
  reuses last frame's pyramid while nothing under it changed. `WgpuRenderer::gpu_tier()`.
- Metal draws backdrop materials (fork patch 0152, docs/material-metal.md) on macOS and iOS: the full glass on Apple7
  and Mac2 GPU families (A14, M1 and later), frost and tint on older ones, matching wgpu's goldens. Each batch
  captures only its reach from the drawable, blurs through its own kept pyramid, and skips capture, blur and the
  pass split while nothing under it changed. `MetalRenderer::gpu_tier()`.
- Test support: `gpui::material_goldens`, the golden scenes and ΔE check every renderer's backdrop rows share
  (docs/material-goldens.md).
- `CornerShape` (`Circular`) on `Style` (`Styled::corner_shape`), `PaintQuad`, `Quad` and `Shadow`, so continuous
  corners can arrive as a new variant.
- Test support: `TestWindow::backdrops()` (the last presented frame's) and `TestWindow::set_gpu_tier`.
- Backdrop renderer follow-up (fork patch 0156, docs/material-cache.md): one capture plan, `gpui::backdrop_plan`,
  for wgpu, Metal and Direct3D 11. Far-apart panes of a batch capture a rect each instead of their union; a later
  batch over an unchanged backdrop reads an earlier capture without splitting the pass again; pyramids are found by
  what they hold, so a reorder recaptures nothing, kept in an LRU cache bounded at 32 MiB of idle pyramids per window.
  A frame-time governor, `MaterialGovernor`, steps a window's material tier down (Full → Blur → Solid) when its
  frames average over 24 ms of GPU time for 45 frames and back up after good windows; it is a fourth input of
  `tier(gpu, reduce_transparency, cap, governor)`, fed by `PlatformWindow::gpu_frame_time()` (`WgpuRenderer` and
  `MetalRenderer::gpu_frame_time()`; none on GL or WebGL2). Test support: `TestWindow::set_gpu_frame_time`.
- Continuous corners (fork patch 0155, docs/corner-shapes.md): `.corner_shape(CornerShape::Continuous)` draws iOS's
  continuous corner, a quarter superellipse reaching 1.528665 times the radius along each edge, on wgpu, Metal and
  Direct3D 11: fills, borders, box shadows, backdrop materials and material shaders (whose prelude gains
  `sd_continuous_rect`). It costs the same GPU time as a circular corner within measurement noise.
- Windows draws backdrop materials (fork patch 0153, docs/material-directx.md): the Direct3D 11 renderer copies only
  each batch's reach rect, blurs it through a mip pyramid, draws the glass shader in one instanced draw per batch,
  and skips the copy and blur when nothing behind changed. Windows report `GpuTier::High` on hardware adapters at
  feature level 11_0 and up, `Low` (Blur) on WARP (also as "Microsoft Basic Render Driver", whose software flag
  DXGI hides) and feature level 10_1.
- Material shaders (fork patch 0154, docs/material-shaders.md): an app's own WGSL as an element's backdrop.
  `App::register_material_shader(wgsl) -> Result<ShaderId, ShaderError>` checks it once against the versioned
  prelude (`// material prelude 1`: `MaterialInput`, `backdrop(pos, blur)`, `sd_rounded_rect`) with naga and
  translates it to MSL (Apple) or HLSL (Windows); `ShaderError` names a prelude version mismatch, a parse error with
  its line, a missing `fn material`, an invalid module or a failed translation. `CustomMaterial::new(shader,
  fallback)` with `param`, `reach` and `opacity` goes in a style as `Backdrop::Custom`, so `.part(.., |s|
  s.backdrop(material))` works on any widget part. Each renderer compiles a shader once; one that can't draw draws
  its fallback colour. A shader that reads the backdrop shares the built-in material's capture and pyramid (wgpu,
  Metal, Direct3D 11).
- Backdrop groups, glow, morph and a blur mask (fork patch 0158, docs/material-groups.md), on wgpu, Metal and
  Direct3D 11. `div().backdrop_group(px(12.))` merges the glass its children paint into one surface that flows
  together within 12 px, drawn as one batch (one capture, one pyramid, one draw) beneath what the children paint
  over it. `BackdropMaterial::glow_at(point, radius, intensity)` lights the glass from within at a press point;
  `morph_from(rect, radius, progress)` grows the shape out of another rect; `mask(start, end, start_alpha,
  end_alpha)` fades the material (and its frost) along a gradient, for scroll edges under bars. All are material
  fields, so `Tween<BackdropMaterial>` animates them. Ported from the owner's glass shader (private).
- examples/widgets: a Materials screen with a ripple on a button's surface and a gradient over the backdrop on a
  slider's track.
- parallax-widgets: the theme sheet (docs/widgets-styling.md#the-theme-sheet). `StyleSheet<P>` (the part × state
  table, `part`, `part_state`, `then`, `resolve`) is public, and `Theme.styles: ThemeStyles` holds one per widget,
  by variant where a widget has variants (`VariantSheet`: `button` by `ButtonVariant`, `dialog` by `Presentation`,
  `list` by `ListStyle`). Every widget layers its theme look, then the sheet, then the app's own styles: Flutter's
  component themes, MUI's `styleOverrides`.
- parallax-widgets: the type ramp `Theme.text: TextTokens` (`display`, `title`, `body`, `body_small`,
  `label_large`/`label`/`label_small` with `control(size)`, `caption`, `caption_small`; a font family and
  fallbacks set on `Root`), each a `TypeStyle` of size, weight and line height. Every widget reads it; no widget has
  a font size of its own (docs/widgets-type-and-material.md).
- parallax-widgets: material roles `bar`, `sheet`, `menu`, `popover`, `tooltip`, `toast`, `sidebar` and `control`
  beside `surface` and `scrim`; every surface widget paints its role.
- parallax-widgets: `ButtonPart::Label` and `ButtonPart::Icon` with `Button::label` and `Button::icon`;
  `SegmentedPart::Label` and `SegmentedPart::Icon` with `SegmentItem::icon`; `ControlMetrics::icon_size`.
- parallax-widgets: `Material::Backdrop(BackdropMaterial)` paints a surface as glass or frost (GPUI's
  `Style.backdrop`), falling back to its `fallback` colour by the window's material tier; `Material::frosted(colour)`
  (the house finish over a colour), `Material::background()`, `MaterialTokens::frosted`.
- parallax-motion: `Lerp for BackdropMaterial` (every field), so `Tween<BackdropMaterial>` is an
  `Animatable<BackdropMaterial>`: glass arrives or changes under any `Motion<f32>` progress.
- parallax-motion: `Spring::from_ratio_stiffness(damping_ratio, stiffness)` (Compose, Android `SpringForce`) and
  `Spring::from_response(response, damping_fraction)` (SwiftUI), mass 1, equal to GPUI's
  `SpringConfig::with_damping_ratio` (docs/motion-values.md).
- `parallax::platform` live system colours (docs/system-colors.md): `observe_system_colors` (a `SystemColors`
  snapshot — accent, accent text, label, secondary label, background, secondary background, separator, selection,
  link and `Contrast` — now and after each OS change, shaped like `Theme::sync_system_appearance`), `system_color`
  (one colour by its OS name, React Native's `PlatformColor`) and `DynamicColor` (React Native's `DynamicColorIOS`).
  Read from NSColor (macOS), UIColor (iOS), Android's colour resources, `UISettings` (Windows), the desktop portal
  (Linux) and CSS system colours (web). Ported from React Native, react-native-macos and react-native-windows.
- Android follows the system dark mode: each Activity's window reports `Configuration.uiMode` as its appearance and
  GPUI's appearance observers run when it changes (before, Android was always light).
- examples/widgets shows the system accent and label beside the theme switch and every role on the Colour screen.
- Tooling: Gate 10's screenshot harness (docs/looks-checks.md). `crates/shot-diff` (dev-only) ports pixelmatch,
  scikit-image's CIEDE2000 and SSIM, and Playwright's stable-screenshot rule and comparator; examples/widgets gains a
  Gallery screen (every widget in its static states) and `--look` / `--appearance` launch options (the web reads
  them from the page's query); the check tables gain a `shot` step; `scripts/presets-checks.sh host` compares the
  Gallery rendered headless with committed goldens, and `scripts/presets-checks.sh <target>` crops each widget by its
  accessibility bounds and measures it against itself (the noise floor) and against a reference app (refapps/, a
  Jetpack Compose Material 3 pilot). CI: the goldens in `essentials-linux`, a `presets` job on nightly, main and
  tags (docs/ci-tiers.md).

### Changed

- parallax-widgets: `TextTokens::with_ramp(family, fallbacks, rows)` builds a type ramp from one table row per role
  (the looks use it). `MenuOpen` is `InPlace` or `FromAnchor { start_scale }` and `LabelPlacement::Floating` carries
  `notch` (both new in 0.6.0: `MenuOrigin` and `FieldTokens::notch` are gone before any release).
- parallax-widgets: every widget's text follows the OS text scale (tooltips, menus, dialogs, calendars, select
  lists, time and date fields and toggle labels did not). A dialog's title is the `title` role (17 px semibold, was
  16 px), a tab bar badge the `caption_small` role (11 px, was 10.2).
- parallax-widgets: the neutral theme's raised surfaces and bars (`surface`, `bar`, `sheet`, `menu`, `popover`,
  `tooltip`, `toast`, `sidebar`) are the house frosted finish (`MaterialTokens::frosted`, owner decision), falling
  back by GPU tier to the colours they had; they look solid until a renderer draws backdrops. The scrim and control
  thumbs stay solid.
- parallax-motion: a spring with an infinite field (a zero `from_response` period) is invalid and lands on its target
  at once, like one with a NaN field.
- `parallax-native-ui` on iOS: `.native_context_menu` opens UIKit's own context menu (`UIContextMenuInteraction`,
  its long press or a secondary click, the element lifted as the preview) and `popup_menu` is UIKit's context menu at
  the point from iOS 17.4, so checked rows show check marks (react-native-menu's `MenuViewImplementation`). Fork patch
  0135 lets recognizers GPUI does not own begin on its view (also the trackpad scroll and an app's own).
- `parallax-native-ui`: `pick_colour` on iOS answers `None` when the picker closes without a choice.
- `parallax-native-ui`: `share` reports the chosen target on Android (`Shared { target }` with the app's component,
  share_plus's rule) and Windows (the app's name), and `Dismissed` when the chooser or window closes without one.
- macOS alerts (fork patch 0136): the first non-cancel answer is NSAlert's default button (Return), the cancel
  keeps Escape, whatever their order; the action sheet's menu is headed by its title.
- GPUI fork patch 0138: `TouchDragKind::Vertical` (Flutter's vertical drag recognizer), and outside a one-axis
  scroll container GPUI's touch pan waits for the pan slop (36 px) while an element competes for the drag, as
  Flutter's arena does; alone it still starts at the touch slop. A `TouchDragKind::Pan` drag (a text field on a touch
  desktop) now wins a slow drag outside a list. Migration: a `match` on `TouchDragKind` needs a `Vertical` arm.
- Check harness (`scripts/widgets-checks.py`, dev-only): `hold` and `right-click` on every backend that can drive
  them (ported from WebDriverAgent, uiautomator2, appium-mac2-driver and Playwright), context-menu rows for iOS, Windows
  and macOS, and an idb read that says "retry the read" runs once more.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `parallax-widgets`: a theme whose font family the text system lacks no longer panics. GPUI panics when neither the
  family nor any of its own last-resort families resolves, which is every family an app did not load on the web
  (`.SystemUIFont`, "Segoe UI Variable", the looks' own). `Root` now sets the first of the theme's fallbacks the text
  system has, else its first family (docs/widgets-type-and-material.md).
- `parallax-native-ui` (Windows): the share logs `native-ui: share: data requested` when the share window asks for
  the data, so a check's dump tells a share window that never came up from one that never closed.
- Fork patch 0159: an `aria_active_descendant` claim is honored only when the focused node is the claimant's nearest
  focusable ancestor (a nested focusable element owns its own claims).
- Check harness (`scripts/widgets-checks.py`, dev-only): the Windows `share` locator matches the focused window of another
  process, not explorer's always-present `ApplicationFrameWindow` (the share row sent Escape to the app); the iPad menu
  bar item is found by sweeping the bar's strip for the item's label, not at the 11-inch iPad's position; Windows
  share logs the app window's activation changes for the next dump.
- Android: system colours follow a contrast change at once (`UiModeManager`'s contrast listener, API 34), not at the
  next appearance change.
- iOS: a presentation of a remote controller (the colour picker, the photo picker) no longer answers `Error::Os`
  while it appears on an iPad.
- wgpu and Metal: a batch drawn after a custom material in the same pass reads its own globals again, not the
  material's uniforms (wgpu failed validation on a backdrop reused after one; fork patch 0156).
- wgpu on GL devices whose buffer bindings must be 16-byte multiples (the Android emulator's GLES): paths draw again;
  such a device carries instance data in a texture, as WebGL2 does (fork patch 0151).
- parallax-widgets: a vertical `Slider` follows a touch drag (it competed as a pan, which GPUI's pan always beat),
  in a vertical list too.
- parallax-widgets: a `Calendar` and a `TimeField` under one focused ancestor no longer panic in debug builds with a
  screen reader on; each claims the active descendant only while it has focus itself.
- cargo-parallax: `cargo parallax --help` (`-h`, `help`) prints the usage and exits 0; `new` without `--plugin`
  points at docs/new-app.md.
- parallax-motion: `Preset`'s doc example compiles (`Duration`, the facade path).
- Android: closing a window no longer throws `NoClassDefFoundError` below Android 14 (`SystemColors.unwatchContrast`
  named an API 34 class; every API 34 reference now sits in a nested class loaded only on 34+).
- parallax-widgets: a press let go outside an ink part ends (its ripple fades; it stayed held), and ink and glow track
  the press with one clock (GPUI's: ink no longer calls `std::time::Instant`, which panics on the web).
- parallax-widgets: a default `Dialog` or `Toast` with a glass material fades in as before where the window draws no
  backdrops (`MaterialTier::Solid`), and with blur its content arrives a beat after the glass instead of showing at
  once; `Doors11`'s hover and focus rows apply to a text field, a time field and a date field (they never matched).
- parallax-native-ui: on Windows, a share dismissed while the app's window was already inactive finishes
  (`Dismissed`) when the window is active again, instead of never answering.
- Backdrop planning (fork patch 0156) weighs at most 32³ / 2 region pairs a frame: past 32 readers it buckets each
  batch's readers by a 4 × 4 grid first (200 panes no longer cost O(n⁴) on the main thread).
- The material governor (0156) judges only frames that drew glass, so slow frames without glass no longer lower the
  tier. Metal draws another frame when a region was skipped on a drawable vended before the layer turned readable
  (new `PlatformWindow::needs_redraw`, default `false`).
- HDR images (0162) are tone mapped on the background executor: the nearest tile the window holds (the SDR rendition
  at worst) paints until the new one is made. HDR tiles stay while unpainted within the idle-tile budget. An Ultra
  HDR photo's gain map turns with its EXIF orientation and is sampled per axis.
- `Background::brightness` scales linear light exactly on every backend (0160, 0161): the colour is decoded with the
  sRGB curve, scaled and encoded again (2.0 was 2.06 times white before).
- wgpu (0161): a float surface the driver refuses falls back to `Standard` on the same adapter instead of rejecting
  it; a second window's surface is configured in error scopes.
- Direct3D 11 (0163): HDR display levels are read again on a monitor change, `WM_DISPLAYCHANGE` and
  `WM_SETTINGCHANGE`, and `hdr_headroom()` returns them cached. Custom materials (0154) compile as shader model 4.1
  on feature level 10_1, so their fallback draws there.
- Ink (`parallax-widgets`): the state layer and ripples stay inside the part's rounded corners.

### Migration

**GPUI (Tier B, fork patch 0150)**

- `parallax::gpui::Primitive` and `PrimitiveBatch` are `#[non_exhaustive]` and gain `Backdrop` / `Backdrops`. A
  `match` on them outside GPUI needs a `_` arm.
- `Style` gains `corner_shape` and `backdrop`; `PaintQuad`, `Quad` and `Shadow` gain `corner_shape`. Struct
  literals add `corner_shape: CornerShape::Circular` (and `backdrop: None` for `Style`), or use
  `..Default::default()` / the `quad()`, `fill()` and `outline()` helpers. `Shadow.pad` is a `u16` now.
- `BorderStyle` is `repr(u16)` (it was `repr(C)`). Only code that reads its bytes notices.
- `Primitive` gains `CustomMaterial`, `PrimitiveBatch` gains `CustomMaterials { shader, range }`, `Scene` gains
  `custom_materials` and `material_shaders`, and `Backdrop` gains `Custom` (all `#[non_exhaustive]` or covered by the
  `_` arm above; fork patch 0154).
- `Window::paint_drop_shadows` and `Window::paint_inset_shadows` take the element's corner shape after its corner
  radii: `window.paint_drop_shadows(bounds, radii, CornerShape::Circular, &shadows)` keeps the old drawing (fork
  patch 0155).
- `PaintBackdrop` gains `group: BackdropGroup` (`BackdropGroup::NONE` for none) and `Style` gains `backdrop_group`
  (`backdrop_group: None`); `BackdropMaterial` gains glow, morph and mask fields (build it with its constructors).
  `PaintBackdrop` is 248 bytes (fork patch 0158).
- `WindowOptions` and `WindowParams` gain `dynamic_range` (`DynamicRange::Standard` in a literal); `MetalRenderer::new`,
  `from_layer` and `metal_renderer::new_renderer` take a `DynamicRange` (fork patch 0160). `WgpuSurfaceConfig` gains
  `dynamic_range` (fork patch 0161). `RenderImageParams` gains `headroom` (`HeadroomStep::SDR`) and
  `AtlasTextureKind` gains `PolychromeHdr` (fork patch 0162).
- `TouchDragKind` gains `Vertical`: a `match` on it needs the arm (fork patch 0138).

**Parallax API (Tier A)**

- `ControlMetrics::font_size` is gone: a control's label size is `theme.text.control(size)`. Before:
  `medium.font_size = px(22.)`. After: `theme.text.label.size = px(22.)` (`label_small` for `Small`, `label_large`
  for `Large`).
- `NavMetrics::{title_font_size, large_title_font_size, item_label_font_size}` are gone: set `theme.text.title`,
  `theme.text.display` and `theme.text.caption`.
- `BadgeTokens::font_size` is gone: set `theme.text.caption_small`.
- `SegmentLabel` gains `Increment` and `Decrement` (the time and date fields' stepper buttons): a `match` on it needs
  the two arms.

## [0.4.1] - 2026-12-03 — Gate 9: native OS UI

Additive on the 0.4 line. Fork `parallax-gpui*` 0.3.16-parallax.0.zed.20261203.3.g0ad6d70 (Zed `0ad6d70`, patches
through 0134 and 0140–0142); AccessKit forks unchanged. Gate check: docs/gate-9.md.

### Added

- `parallax-native-ui` on macOS (docs/native-ui-macos.md): `popup_menu`, `.native_context_menu` and
  `action_sheet` as NSMenus, `pick_date` as an NSDatePicker popover, `share` through NSSharingServicePicker and
  `pick_colour` through NSColorPanel. Ported from GPUI Kit, react-native-macos and Chromium.
- `parallax-native-ui` on Windows (docs/native-ui-windows.md): `popup_menu`, `.native_context_menu` and
  `action_sheet` as `TrackPopupMenuEx` menus, the app's menu bar as an `HMENU` on each window that places
  `AppMenuBar` (a window with its own title bar keeps the in-window bar), `pick_colour` through `ChooseColorW` and
  `share` through the Windows share window. Ported from GPUI Kit, muda, Chromium and React Native macOS.
- New plugin `parallax-native-ui` (docs/native-ui.md): `alert`, `action_sheet`, `popup_menu`,
  `.native_context_menu`, `set_app_menus` with an in-window `AppMenuBar`, `pick_date`, `share`, `pick_files`,
  `pick_images`, `save_file` (with `PathFilter`s), `pick_colour`, `route(Item)`; one presentation at a time
  (`Error::Busy`). The OS's UI where Parallax drives it today (macOS and Windows alerts and file dialogs, the Linux
  portal, the macOS menu bar), parallax-widgets fallbacks elsewhere; each target's own UI is below. Apps add
  `parallax-native-ui = "0.4.1"` beside `parallax`. It needs `parallax` 0.4.1 (the `PathFilter`s, `ColorPicker`).
- `parallax-native-ui` on the web (docs/native-ui-web.md): `pick_files` and `pick_images` through a file input
  (`accept` from the filters), `save_file` through `showSaveFilePicker` or an `<a download>`, `pick_date` and
  `pick_colour` through `showPicker()` (opaque colours) and `share` through `navigator.share` where the browser has
  them (route probes; the widgets fallbacks otherwise); a call outside user activation answers
  `Error::NeedsUserActivation`. Ported from file_selector_web, share_plus_web and rfd.
- `parallax-native-ui` on Android (docs/native-ui-android.md): `action_sheet` as the list dialog, `popup_menu` and
  `.native_context_menu` as `PopupMenu` (the context menu after a long press), `pick_date` as the date and time
  dialogs (DateTime: the day, then the time), `share` through the chooser with files as content URIs (a ported
  `FileProvider`; the plugin adds its `<provider>`), `pick_images` through the photo picker; `alert`, `pick_files`
  and `save_file` now use parallax-android's dialogs. Ported from React Native, Expo, react-native-menu,
  datetimepicker, image-picker and AndroidX. `ParallaxActivity.dialogModule()` (Java) lets plugins show their
  dialogs through the Activity's one `DialogModule`.

- Fork (`parallax::gpui`): file-type filters for path prompts, `PathFilter` with
  `App::prompt_for_paths_filtered` / `prompt_for_new_path_filtered`, used by macOS, Windows and the Linux portal
  (patch 0128, the backends in 0140–0142; additive, the old methods are unchanged). Windows and the portal show
  several filters as a dropdown with "All supported files" (their union) first, and the portal's globs match either
  case. docs/os-dialogs.md.
- Android: `Window::prompt` is a native `AlertDialog` (React Native's DialogModule, ported), `open_url` opens links
  (Flutter's UrlLauncher), and the file prompts use the storage access framework with filters (picks copied to the
  cache, saves written back). Plugins get `ParallaxActivity.addActivityResultListener` / `addOnDestroyListener`
  (Java, Flutter's ActivityPluginBinding shape). New `parallax_android::Error::Busy` / `Documents` variants
  (additive: `Error` is `#[non_exhaustive]`). docs/android-dialogs.md, docs/plugins.md.

- `parallax::widgets::ColorPicker` and `ColorPickerState` (docs/widgets-color-picker.md): a saturation × brightness
  area, hue and optional alpha sliders, a hex field and named swatches, by keyboard (React Aria's area keys), pointer,
  touch and screen reader (a slider per area channel with React Aria's value text, a list box of swatches);
  `ColorPickerEvent::{Change, Release}`, `ColorPickerPart` × `State` styles, `ColorPickerMotion`, and the theme's
  `theme.color_picker` (`ColorPickerTokens`). Ported from GPUI Kit's `color_picker.rs`. Additive.
- Fork, iOS: `window.prompt` shows a `UIAlertController` (patch 0129), file open and save go through
  `UIDocumentPickerViewController` (patch 0130), and `set_menus` fills the iPad menu bar, with `get_menus` and
  `on_app_menu_action` (patch 0131: an "Edit" menu joins UIKit's, so its cut, copy, paste and select all keep
  working; only ⌘ or ⌃ chords become key commands). They answered `None`, an error or nothing before.
- `cargo-parallax`: a plugin's `ios.sources` also compiles `.mm` (Objective-C++) files, by `clang++`, and links
  libc++ when it has one, so React Native's `.mm` modules port as they are. docs/plugins.md.
- `parallax-native-ui` on iOS (docs/native-ui-ios.md): the alert, action sheet (iPad popover at its anchor),
  popup and context menus (`UIEditMenuInteraction`; the context menu on GPUI's long press), `pick_date`
  (`UIDatePicker` in a sheet or iPad popover), `share` (`UIActivityViewController`, text, link and files),
  `pick_images` (`PHPickerViewController`, picks copied to tmp), `pick_colour` (`UIColorPickerViewController`) and
  the file pickers and iPad menu bar of patches 0129–0131 are the OS's now. Ported from React Native's
  `RCTActionSheetManager.mm`, react-native-menu, react-native-datetimepicker and react-native-image-picker. New
  `Error::Invalid` (additive: `#[non_exhaustive]`): `pick_date` with `min` after `max` (datetimepicker's rule).
- `parallax::widgets::color8` (`to_rgba8`, `from_rgba8`, `to_hex`, `from_hex`): the colour picker's one 0–1 → 8-bit
  rule, which parallax-native-ui's OS pickers share. `parallax::platform::Target::name()` (`macos`, `ios`, …).
  Additive.
- `scripts/widgets-checks.sh` runs on macOS's bash 3.2 again (its app table is a `case`).
- `parallax::gpui`: `Window::paint_animation(paint, cx)` (fork patch 0132): a paint closure the window calls again
  before each present that has nothing else to draw, in its place in the scene, so an endless animation renders,
  lays out and paints no view. `Window::simulate_present` (test-support) does what such a present does.
- `parallax::android::jni_helpers` (`framed`, `optional_string`, `string_array`, `read_string_array`): the JNI
  helpers parallax-android's services use, for plugins (docs/plugins.md). Additive.
- `parallax::android::commit_saved_file(window, path)`: copies a saved file to the document the user chose now and
  returns the copy's error (docs/android-dialogs.md). Additive.

### Changed

- Android and iOS: `window.prompt` shows the OS's alert (`AlertDialog`, `UIAlertController`) where it showed GPUI's
  in-window fallback, so an app that styled the fallback sees the OS's look there now.
- `parallax-native-ui`: every OS colour picker answers 8-bit channels (iOS answered its components unrounded); the
  iOS menu bar route is `Native` only on an iPad (an iPhone has no menu bar: `Unsupported`); `action_sheet` with no
  actions answers `Error::Invalid`, and `popup_menu` with no rows answers `None` without showing.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `parallax-native-ui`: a presentation always ends, so a lost answer no longer leaves every later call `Busy`
  until relaunch: its window closing cancels it (the caller's task resolves at once), a fallback the app closes
  (`Modals::close_all`, a replaced `Root`) cancels it, and the paths that never answered now do: an empty popup menu
  (fallback, Android, iOS), an Android Activity without a document picker, an iOS presentation made while the last
  one was still dismissing (answers now wait for the dismissal), a share UIKit closed silently, a second iOS menu
  opened from the first's choice, a macOS colour panel or date popover outlived by its window. Also: iOS dates are
  Gregorian whatever the person's calendar (Buddhist, Japanese, Hebrew calendars answered wrong years), several
  iOS photo picks no longer race on one array, the Windows desktop action sheet opens at the pointer without an
  anchor (as on macOS), `&` in Windows menu labels shows, a Windows share whose file fails shares nothing, a web
  colour or time pick that the next press beat is kept (a time ends when its picker closes), a browser without the
  input `cancel` event ends a file pick at the next press, a web download's object URL is revoked, and a browser's
  permissions-policy refusal is `Os`, not `NeedsUserActivation`.
- `parallax-motion`: `Motion::to(target, transition)` toward the target a running motion already heads to keeps that
  motion's transition (it switched to the new one before): retarget to a different value to change the transition.
- `parallax-widgets`: endless animations (an indeterminate `ProgressBar`, a `Spinner` without a value, `Skeleton`'s
  pulse and shimmer) re-rendered their whole window every frame: they asked for frames, which notify the enclosing
  view. They are paint animations now, so each frame replays the scene and paints only them. The widgets demo's
  feedback screen, headless at 29 frames/s: 0.94 → 0.45 ms CPU per frame on Wayland, 1.17 → 0.47 ms on X11, no view
  rendered after the first frame. A skeleton's pulse now dims its bones' paint (part styles included), not a
  background set on the skeleton itself.
- Linux X11: a visible window's refresh timer ticked at the display's rate while idle (fork patch 0133, gpui_apple's
  frame demand ported): it parks after a tick with nothing to draw and GPUI wakes it. An idle window: 68 → 8
  wakeups/s, 0.3 → 0.0 % CPU, as on Wayland.
- Web: replacing a field's selection with text that starts or ends like it dropped the shared characters (select all
  of `#3B82F6`, type `#ff0000`: the field read `ff0000`): the IME mirror's edit now lands relative to the selection
  at both ends (fork patch 0134).
- Android save prompts: the write-back watcher follows the file's directory, so an atomic write (a temp file renamed
  over the path) reaches the document; it was never copied.
- Android file prompts: a device without a document picker (TV, Wear, kiosk builds) answers the prompt with an error
  and leaves no prompt open; every later prompt answered `Busy` before.
- `parallax-native-ui` on Android: a file share works on API 28 (it used the API 29 `FileUtils.copy`); each share
  deletes the last share's copies and revokes their grants; a popup menu with no row to show answers a dismissal
  (it never answered), shows once its anchor is laid out, and an Activity destroyed under it no longer removes the
  anchor twice; date pickers offer the `min`/`max` days in the device's zone and clamp every answer to them; the
  date-then-time chain, a failed photo copy and a document with no display name answer instead of hanging or
  crashing.
- `scripts/android-smoke.sh`: a device that drops off adb is reconnected by serial and never by restarting the
  shared adb server (that dropped the other emulators); a tap, key or text step is never sent twice.
- `parallax-motion`: `Motion::to` with the target the motion rests at or already heads to is a no-op (Flutter's
  `animateTo` and implicit-animation rule). It restarted the motion, so a view that retargets on every render, as
  `TextField` does with its outline and error fade, asked for a frame forever: any window with a text field redrew
  at the frame rate while idle (29 frames/s in an unfocused window headless on Wayland and X11, 0 now; idle CPU
  1.6–2.9% to 0.0–0.2%).
- `parallax-motion`: a timed transition ends exactly on its target (Flutter's `Tween.transform`), not on a lerp to it:
  a colour (lerped in RGB, held in HSL) landed a rounding off, so an invalid `TextField`'s outline, retargeted to the
  same red each render, restarted forever (120 frame requests a second on the host).
- `parallax-widgets`: a focused `TextField` asked for a frame on every caret blink (it told the IME the caret moved
  when the blink only hid it); popups, sheets and tooltips now record the bounds they lay out with in the next frame
  through one helper that asks for that frame when they change and never otherwise (the toast fix below, made
  general): an open popup whose trigger moved kept last frame's size cap until something else drew.
- `parallax-widgets`: with reduced motion (the OS's animations off), a new toast sat one toast-height below its place
  until something else drew the window: the stack places toasts by last frame's size and no motion asked for the
  next frame. A toast now asks for a frame when its size changes. Seen on Windows CI, whose runner has animations off.
- The fork crates move to `parallax-gpui*` `0.3.16-parallax.0.zed.20261203.3.g0ad6d70`: new patches 0128 (path
  prompt filters, the core) with 0140–0142 (filled on macOS, Windows and Linux), 0129 (the iOS alert prompt), 0130
  (the iOS document picker), 0131 (the iPad menu builder) and 0132–0134 (paint animations, the X11 refresh timer,
  the web IME edit range), all listed above; patch 0127 is rewritten in git format.
- Tooling (no published crate changes): `scripts/sync-fork.sh` rebuilds our Zed fork's `parallax` branch again:
  `patch-paths.sh --fork` (was `--drop-manifests`) leaves out gpui-pre-only files, so patch 0123 becomes an empty
  fork commit, and patch 0127 is in git format. The widget checks give Android and iOS 30 s for a node to stand
  still (their reads take seconds), name failure dumps without `:`, and skip the iPad's AM/PM double tap again;
  `android-smoke` reconnects and retries a step once when the emulator goes offline (ported from appium-adb).

## [0.4.0] - 2026-12-03 — Gate 8: stylable widgets, and the API rule

The first line under the API rule (docs/api-stability.md): apps and plugins depend on `parallax` alone, its own API
(Tier A) is semver-checked, GPUI is re-exported as `parallax::gpui` (Tier B). It also closes Gate 8: the widgets and
fixes written for a 0.3.1 that was never published are folded in below, each under its own bold line. Migration
guide: docs/migrations/0.4.md.

Upstream sync: GPUI from Zed main `0ad6d70` (2026-12-03) through the gpui-pre fallback (docs/vendor-zed.md), fork
`parallax-gpui*` 0.3.16-parallax.0.zed.20261203.1.g0ad6d70. All patches carried, none dropped (upstream fixed
nothing we patch); Rust stays 1.100.0.

### Added

- `parallax` is the one crate apps and plugins depend on (docs/facade.md): short module names `parallax::widgets`,
  `::motion`, `::platform`, `::ext`, and `::android` (Android) and `::web` (web); `parallax::prelude` (GPUI's
  prelude and core types, common widgets and theme, the extension traits apps call daily from widgets, motion and
  ext, `run`); `parallax::Error`; a `test-support` feature (GPUI's test platform); backend items for native views,
  `parallax::linux::{NativeViewBuffers, Committed}` and `parallax::windows::{composition_device,
  on_composition_device_changed, set_native_view_automation_provider}`.
- `parallax::android::jni`: the `jni` crate plugins call their Java with, re-exported as Tier A (docs/plugins.md).
- `parallax-gpui` (fork patch 0123): GPUI's macros (`actions!`, `#[derive(IntoElement)]`, `#[gpui::test]`, ...)
  resolve through `parallax::gpui`, so an app needs no `use parallax::gpui;`.
- `cargo parallax new --plugin <name>`: a plugin crate on the `parallax` facade only (`parallax = "0.4"`), with Java
  and Swift skeletons declared in `[package.metadata.parallax]`, an example app, a README with the plugin ↔ parallax
  compatibility row, `MIT OR Apache-2.0` licence files, the line's `rust-toolchain.toml` and a CI workflow for the
  plugin's own repository (facade-only check, tests, `cargo parallax build` on Android, iOS and the web, semver checks)
  (docs/plugins.md).
- Plugin native code: `cargo parallax` reads `[package.metadata.parallax]` from every package the app depends on.
  Android: `java` (a source dir), `permissions`, `application` (XML placed inside `<application>`) and `proguard`
  (keep rules); iOS: `sources` (`.swift` and `.m`, compiled per target and linked into the app's binary),
  `frameworks` and `info_plist` keys. Pattern from Expo's module autolinking, Flutter's plugin pubspec and Tauri's
  mobile plugin folders (ledger rows in third_party/expo, flutter and tauri).
- `examples/plugin-hello`: the sample plugin, made by the template, whose Java and Swift read back a manifest
  `<meta-data>` and an Info.plist key (never published).
- From upstream: `App::set_restart_arguments`; `Window::can_preview_files` / `preview_file` (macOS Quick Look);
  `VisualTestContext::simulate_accessibility_activation` (same as `simulate_a11y_activation`, patch 0073).
- Policy docs: docs/api-stability.md (Tier A and B, semver per line, what counts as breaking, deprecation over two
  lines, `release/0.N` branches), docs/compatibility.md (line → fork version, Zed commit, Rust, minimum iOS and
  Android), docs/migration-template.md.
- Tooling: tiered CI, a change runs only the tiers it can break (core, essentials, plugins, docs), with one required
  `tier <name>` check per tier; main, `release/*`, tags and manual runs run everything (docs/ci-tiers.md).
  Public-API snapshots in `api/` (cargo-public-api) and cargo-semver-checks against the last published versions of
  `parallax`, `parallax-widgets`, `parallax-motion`, `parallax-platform`, `parallax-ext` and `parallax-android`
  (documented for Android); `scripts/sync-upstream.sh` prints whether a sync is a patch
  or the next line (docs/api-checks.md). `scripts/check-facade-deps.sh` fails when an example or plugin depends on
  `parallax-gpui*`, an inner `parallax-*` crate or `parallax-ios` (a plugin's own repository: every member, its
  example app included). A widgets or motion change also runs the device jobs that run hello and native-view, and
  every change runs the docs check.

**Gate 8 widgets and fixes (written for a 0.3.1 that was never published; they ship in 0.4.0)**

- `parallax-widgets` dialogs and sheets: the body scrolls between a fixed header and footer; `Dialog::width`
  (theme `size.dialogs`), `size`, `close_on_scrim_press`, `drag_to_close`, `close_button` (on for a dialog, last
  in Tab order), `header`, `close_icon`; `Modals::close_all`; footer buttons wrap; dialogs keep inside the safe
  area and above the on-screen keyboard, sheets reach under the safe area on their edge; the scrim takes the
  wheel and hover; platform back (Android back and predictive back, iOS edge swipe, browser back, Back key, mouse
  back) closes the top dialog through `on_cancel` (`CloseReason::Back`, new variant: breaking for exhaustive
  matches); sheets bordered and rounded only on their inner edge. Fixed: a second Enter or click while a dialog
  closed ran its `on_ok` and `on_close` again. docs/widgets-dialog.md.
- `parallax-widgets` bottom sheets: detents (`Detent::{Fraction, Height, FitContent}`, `MEDIUM`, `LARGE`),
  `start_detent`, `Modals::snap_to`/`detent`, `on_detent_change`, Flutter's snap rule and scroll hand-off, a drag
  anywhere on the sheet, `largest_undimmed_detent` (non-modal below it), `KeyboardBehavior`, an adjustable grabber
  (`grabber`), `detached`, a 640 px max width. Theme: `motion.sheet`. docs/widgets-sheet.md.
- `parallax-widgets` dialog styling: `Styled` on `Dialog`, `DialogPart` × `State` styles, `DialogMotion`
  (`enter`, `exit`, `snap`).
- `parallax-widgets` switch rows: `Accessory::Switch(on)` makes a `ListRow` one switch (Flutter's `SwitchListTile`):
  screen readers hear a switch and its state instead of a button with a value (new variant: breaking for
  exhaustive matches on `Accessory`). docs/widgets-lists.md.

- `parallax-widgets` lists and scrolling (docs/widgets-lists.md, widgets-scroll-view.md, widgets-card-avatar.md):
  `ScrollView` (a keyboard-scrollable Tab stop on GPUI's scroll container) with pull to refresh (`on_refresh` returns
  the work's `Task`; one `RefreshState` machine with Flutter's Material and Cupertino rules, picked per target by
  `RefreshStyle::of`; touch and trackpad pulls, F5 and Ctrl/Cmd+R, a screen reader's Refresh button, reduce motion);
  `List`, `ListSection`, `ListRow` (plain, grouped and inset-grouped looks; leading, title, subtitle, trailing and
  accessory slots; separators; selected and disabled rows) with swipe actions (`SwipeAction`: the touch arena against
  the list's scroll, React Native Gesture Handler's release rule, Flutter's full swipe, destructive styling, and a
  context menu for mouse, keyboard and screen readers); `VirtualList` + `VirtualListState` (GPUI list virtualization,
  sections with sticky headers, single or multiple selection, listbox keys with the row as active descendant,
  `VirtualListEvent`); `Card` (header, media, content and footer slots; pressable as one button); `Avatar` and
  `AvatarGroup` (image with initials or icon fallback, sizes, status dot or slot, "+N"). Every one follows the styling
  contract (`ListPart`, `ScrollViewPart`, `CardPart`, `AvatarPart`; `ListMotion`, `ScrollViewMotion`, `CardMotion`).
  Theme: a `lists` token group (`ListTokens`) and `motion.swipe`, `motion.refresh_snap`, `motion.refresh_dismiss`.
- `parallax-widgets` `Scrollbar` (ported from gpui-kit; docs/widgets-scrollbar.md): track and thumb on the trailing
  edge (left in RTL) and the bottom, thumb drag by mouse or finger, track click pages, least thumb length, hover
  expansion; auto-hiding for a finger and always shown for a mouse (`ScrollbarMode::for_pointer`), or a mode picked
  with `.scrollbar(Scrollbars::…)` on `ScrollView`, `VirtualList` and multi-line `TextField`; menus and Select/Combobox
  lists show one. Hidden from screen readers. `ScrollbarPart`, `ScrollbarMotion`; tokens in `theme.lists`.
- `parallax-widgets` reorder: `ListSection::on_reorder` and `VirtualList::on_reorder(from, to)`. A grip on each row
  (mouse or finger), rows sliding aside and the drop landing (`ListMotion::reorder`, Flutter's
  `SliverReorderableList` rule), edge auto-scroll (gpui-kit's speed), Alt/Option+Up/Down, and "Move up"/"Move down"
  screen-reader actions (`move_labels`). Swipe actions are now also screen-reader custom actions.
- `parallax-widgets` `VirtualList`: type to find (`text_value`; React Aria's `useTypeSelect`, 1 s) and range
  selection (Shift+click, Shift+arrows/Home/End/Page; React Stately's selection manager).
- `examples/widgets`: a Lists screen (settings list, card, avatars, a 503-row inbox with pull to refresh, swipe
  actions, type to find and reordering, reorderable favourites) and its check rows; the checks drive custom actions.
- Accessibility custom actions (`aria_custom_action`, GPUI patch 0120) reach screen readers on Android, iOS, macOS
  (AccessKit fork patch 0021), Linux (0020) and the web (a button each); docs/widgets-a11y-actions.md.
- `parallax-widgets` `TextField`: the text sits in a GPUI scroll view, so a finger drag scrolls overflowing text
  (vertical in a text area, horizontal in a single line) with the platform's physics and flings, long press,
  double tap and handles still select, and at the text's edge the drag goes on to the page (patch 0111 now also
  chains scrolls: the innermost view that moves takes a scroll event). The Android selection toolbar offers Share
  (Flutter's `PlatformPlugin.share`, `parallax_android::share_text`; `text_field::ShareText` is the hook the facade
  sets). `parallax-ext`: `ToolbarButton::Share` and `toolbar_buttons`' new `Share` argument (breaking).
- `parallax-widgets` `TextField` (fix round): a multi-line mode (`multi_line(min_rows, max_rows, submit)`: wraps,
  grows between its rows then scrolls, Enter breaks the line, a chosen Enter chord submits, Up/Down by visual line,
  page keys, one accessibility run per line); the text scrolls inside the field so long text and the caret stay in
  view; Flutter's per-platform key table (`text_field::keys`, chosen by the host OS, a browser on a Mac included):
  word, line and document moves, Shift to extend, Cmd/Ctrl/Alt deletes, the Cocoa Ctrl keys on Apple hosts,
  clipboard, Shift+Delete / Shift+Insert / Ctrl+Insert, undo and redo (Flutter's `UndoHistory`); a blinking caret
  (gpui-base's, the theme's new `motion.caret_blink`); `Focus` and `Blur` events, `focus`, `set_selection`,
  `selection`; `description` (helper text), `invalid` / `set_invalid` (danger outline, the message under the field,
  AccessKit `invalid`) and `required`; `set_secure` / `set_configuration` (a password reveal button); at least the
  touch-target minimum tall; parts, part states and `TextFieldMotion` (docs/widgets-styling.md). A focused field
  asks the scroll views around it to show it above the on-screen keyboard.
- GPUI fork patch 0111: a scrolling `Div` reveals bounds a descendant asks for with `Window::request_autoscroll`
  (Flutter's `showOnScreen`), as `List` did.
- `parallax-widgets` feedback widgets (ROADMAP Phase 8 batch 3), ported from GPUI Kit, Flutter and Sonner's rules:
  `Toasts` / `Toast` (a window-level host: `show`, update by id, `dismiss`, `dismiss_all`, `promise`, `configure`;
  `ToastMode::Stack`, `Queue`, `Expanded`; info, success, warning and danger rows; an action and a close button;
  pauses on hover, focus, a held pointer and a hidden window; swipe by touch and mouse on Flutter's `Dismissible`
  rule; any corner, mirrored in right to left, inside the safe area and above the keyboard; F6 focuses, Escape
  closes; a polite or assertive live region), `ProgressBar` (range, buffer, value text, Flutter's endless
  animation), `Spinner` (Material circular and iOS spokes looks from the theme, endless or a value), `Skeleton` and
  `SkeletonGroup` (rect, circle, text lines; pulse or shimmer; hidden in a busy group), `Badge` (count with a cap,
  dot, text; a logical corner; read as its child's description). Each follows the styling contract (parts, states,
  `<Widget>Motion`); endless animations ask for no frames when hidden or under reduced motion. New theme group
  `theme.feedback` (`FeedbackTokens`: status colours, toast, progress, spinner, skeleton, badge rows): a `Theme`
  built by hand needs the field (breaking; nothing is published yet). The widgets demo has a Feedback screen with
  check rows; `a11y-table` reads `busy` and `description`. docs/widgets-toast.md, docs/widgets-feedback.md.
- `parallax-widgets`: the theme as data (`Theme`: colour roles, control sizes, the touch-target minimum from the
  platform behaviour table, radius, shadow, motion and material tokens; the neutral light and dark preset, set with
  `Theme::set`), the overlay layer ported from GPUI Kit's gpui-base (`Root`, `Popup`, `Positioner`, focus traps),
  `Button` and `Popover` (keyboard, mouse, touch, screen reader, open and close on parallax-motion). Docs:
  docs/widgets.md.
- `parallax-widgets`: `text_field::TextField`, the text field that was examples/hello's (IME, Flutter's
  selection gestures and overlay, screen-reader editing), now with a label and placeholder (the placeholder is
  the accessibility node's), secure input drawn masked, an `Editing` state (editable, read-only, disabled), a
  max length, gpui-base's `MaskPattern`, leading and trailing slots and `TextFieldEvent` (change, submit,
  select). Look values come from the theme. docs/widgets-text-field.md.
- `parallax-widgets`: `Select` (dropdown) and `Combobox` (editable, list autocomplete on `TextField`), on
  gpui-base's ported `SelectRoot` and `ComboboxRoot`: WAI-ARIA APG keys (arrows, Home/End, Page Up/Down,
  type-ahead, Enter/Space/Escape/Tab), mouse, touch (touch-target rows, a drag scrolls), screen readers (combobox,
  expanded, listbox and options with position and set size, the active option as focus in a select), open and
  close on the theme's motion. New theme token `size.list_max_height`; `TextField` is `Focusable`.
  docs/widgets-select.md.
- `parallax-ext`: `text_formatter`, Flutter's `LengthLimitingTextInputFormatter`.
- `parallax-platform`: the behaviour table's `max_length` column (`MaxLengthEnforcement`, Flutter's
  `getDefaultMaxLengthEnforcement`).
- `parallax-widgets`: `Slider` (one value or a range, horizontal or vertical, steps), `Switch`, `Checkbox` (with the
  mixed state), `Radio` and `RadioGroup`, ported from gpui-base: WAI-ARIA keys (right to left mirrored), click, tap
  and touch drags past the platform's touch slop, screen reader nodes (slider value, Increment, Decrement, SetValue;
  toggled and mixed; radio set positions), thumbs sliding on the theme's new `motion.toggle`, sizes from the new
  `size.toggles`. Docs: docs/widgets-toggles.md.
- `parallax-widgets`: `Calendar` and `DatePicker` ported from gpui-base (single dates and ranges, disabled dates and
  min/max, the WAI-ARIA date picker grid keys, screen-reader grid, touch-sized days, labels for other languages).
  Docs: docs/widgets-calendar.md.
- `parallax-widgets`: `Tooltip` (hover and keyboard-focus delay, long press on touch, Escape, described-by),
  `DropdownMenu` and `ContextMenu` (submenus, check and radio rows, separators, labels, shortcut hints; WAI-ARIA menu
  keys with type-ahead, mirrored in RTL; right click, long press, Shift+F10), `Modals` with `Dialog` (modal and alert
  dialogs and edge sheets: focus trapped and returned, Escape and scrim, the modal flag; a bottom sheet dragged or
  flung down closes by Flutter's `BottomSheet` rule). Theme: tooltip timing tokens. Docs: docs/widgets-tooltip.md,
  docs/widgets-menu.md, docs/widgets-dialog.md.
- GPUI fork (patches 0108–0110): `aria_has_popup`, `aria_autocomplete`, `aria_invalid`, `aria_required`,
  `aria_disabled`, `aria_busy`, `aria_modal`, `aria_hidden`; `aria_controls(id)` (names an `accessibility_id`) and
  `aria_active_descendant_for(&FocusHandle)` (a combobox's highlighted option is announced while focus stays in its
  field); the topmost modal node now hides what is painted under it from every screen reader, as Flutter's
  `BlockSemantics`. Mapped on macOS, Windows and Linux (AccessKit fork patches 0017–0019), Android (popup, content
  invalid, field required from API 36) and the web (`aria-haspopup`, `aria-autocomplete`, `aria-invalid`,
  `aria-controls`, `aria-activedescendant`, `aria-busy`, `aria-hidden`, also on a focused field's IME mirror).
  docs/widgets-a11y-props.md.
- `parallax-web`: the semantics DOM gives combo boxes, list boxes, options, tooltips, grids and grid cells their
  ARIA roles (`combobox`, `listbox`, `option` with `aria-selected`, `tooltip`, `grid`, `gridcell`); they read as
  buttons and groups before. `parallax-ios`: combo boxes, menu items and clickable options and grid cells have the
  Button trait. `parallax-android`: an alert dialog is an `android.app.Dialog`.
- `parallax-widgets` overlays: a `Popup` (popover, select, menu, date picker) opens on its anchor's side and flips
  to the other side when only that one has room, keeps clear of the safe area and the on-screen keyboard
  (`window.insets()`), and caps its content at the room left so long content scrolls (React Aria's available-space
  rule). New: `ResolvedPosition::available`, `available_size`, `max_size`, `Placement::opposite`,
  `follow_active_item` (keeps a list's active row in view), `Popover::appearance(false)`.
- `parallax-widgets`: `Theme::sync_system_appearance(window, cx, build)` follows the OS light/dark setting while
  the app keeps the returned subscription (opt-in; a set theme stays fixed), `Appearance::of_window`.
- parallax-gpui test support (patch 0112): `simulate_window_insets_change`, `simulate_window_appearance_change`.
- `parallax-widgets` toggles: `size(ControlSize)` and a logical `label_side(LabelSide)` on switches, check boxes and
  radios, whose rows mirror in right to left; a switch's thumb rests on the start edge and can be dragged (Flutter's
  switch drag); `RadioGroup::selected_index`, `on_change` and `disabled`, its horizontal row mirrored in RTL;
  `invalid` and `required` on every toggle and radio group (screen readers hear them; patch 0108).
- `parallax-widgets` slider: `ValueMapping` (linear, logarithmic, custom) is back; values snap and read at the
  step's precision (0.3, not 0.30000001192092896); `value_text` (screen readers' value text); a range's thumbs are
  named apart ("Price, Minimum", or `thumb_labels`); coincident range thumbs part in the drag's direction (Flutter's
  range thumb selector); `SliderEvent::Start`; `reverse`, `tab_stop`, `track_focus`, `size`; the focus ring shows for
  keyboard focus only.
- `parallax-widgets` styling contract on toggles and the slider: `.part`/`.part_state` (`TogglePart`, `SliderPart`;
  `State` gains `Mixed`), `.motion` (`ToggleMotion`: thumb, check; `SliderMotion`: thumb), slots (`slot` for a
  toggle's mark or switch thumb, `Slider::thumb_slot`); a check box's and radio's mark fades on the check motion.
- `parallax-widgets` menus: long menus and submenus scroll (theme `size.menu_max_height`, capped at the room the
  window leaves) with the highlighted row kept in view and opening on the checked row; dropdowns flip above their
  button; `size.menu_max_width` with truncated labels; `MenuItem::action` (dispatched to `action_context`, the
  shortcut shown from the action's key binding, per OS), `leading` and `content` slots, `danger`,
  `close_on_select(false)`; `on_open_change` and a controlled `open`; an empty menu never opens (a context menu
  passes the press to the enclosing one); separators collapse; Tab closes the menu; the Menu key opens a context
  menu; radio sets and labelled sections are groups, rows carry position and set size, submenus are named after
  their row, the button and submenu rows announce `has_popup`; RTL rows are mirrored; a submenu's pointer grace
  area (Radix). Styling: `Styled` on both menus styles the surface, `part`/`part_state` with `MenuPart` and the shared
  `State`, `motion` with `MenuMotion` (open, close, submenu, highlight). docs/widgets-menu.md.
- `parallax-widgets` styling contract (docs/widgets-styling.md): `State`, `PartStyles` (a style per widget part and
  per part × state, layered theme → instance → part → states → disabled) and `Customize` for `<Widget>Motion`
  overrides. `Button` follows it (`ButtonPart`, `ButtonMotion`, `.part`, `.part_state`, `.motion`) and gains
  `.toggled(bool)` (`aria-pressed`), `.loading(bool)` and `.on_hover(f)`; its hover ignores taps (no sticky hover on
  touch screens) and its label follows the OS text scale without clipping.
- `parallax-widgets`: `Popover` and `Tooltip` follow the styling contract (`PopoverPart`, `PopoverMotion`,
  `TooltipPart`, `TooltipMotion`; `Tooltip` styles the box around its trigger). `Tooltip` wraps at the new theme
  token `size.tooltip_max_width`, goes with a trigger removed while it shows, follows its trigger as it moves, stays
  while the pointer is on it (WCAG 1.4.13), and takes `.show_delay(Duration)` per trigger.
- `parallax-widgets`: `TimeField` (ported from gpui-base: hours, minutes, seconds, AM/PM per `HourCycle`) and
  `DateField` (year, month, day in a `DateOrder`) on one segment engine: digits, arrows, React Aria's
  PageUp/PageDown/Home/End, a spin button per segment named "<segment>, <label>", the touch keyboard's number layout,
  `FieldPart` styles and a `render_segment` slot. docs/widgets-time-field.md.
- `parallax-widgets` `Calendar`: `DateBounds` (`bounds`, `set_bounds`: paging, keys and the year view stop at the
  first and last day), day cells named by their full date ("Monday, 7 September 2026"; `day_name` for another
  language), `CalendarPart` / `CalendarMotion` (a new month fades in by `page`), a `day` content slot. Fixed: the year
  view opens on the shown year; a month or year pick keeps keyboard focus in the grid; the month and year pickers
  mirror in right to left.
- `parallax-widgets` `DatePicker`: a committed value apart from the calendar's draft (an unfinished range or Escape
  changes nothing), `cleanable` (clear button, Delete/Backspace), `presets` (`DateRangePreset`), typed entry
  (`DateEntry::Field`, refused dates read invalid), `bounds` / `set_bounds` / `set_year_range`, `calendar_label`,
  `day_name`, `segment_label`, `clear_label`, `DatePickerPart` / `DatePickerMotion`, `value`, `calendar` and `field`
  customisers; the trigger says it opens a dialog (`has_popup`). docs/widgets-date-picker.md.
- `parallax-widgets` `DatePicker`: date and time. `DateTime` (jiff `civil::DateTime`s), `Granularity` (day, hour,
  minute, second; React Aria's), `hour_cycle`, `default_time`, `set_date_time`, a time row in the popup and a
  `TimeField` beside typed fields, `time_label`, `time_field` customiser, `DatePickerPart::TimeRow`;
  `TimePrecision::Hour`. On a compact window opened by touch the calendar shows in a bottom sheet fitting its content
  (a visible table, `PickerPresentation::{Auto, Popover, Sheet}` forces one; `DatePickerState::panel`).
- `parallax-widgets` `Calendar`: the arrow keys move inside the month and year views (Enter picks), the toggles hand
  focus to the grid, and Escape steps back to the day view before a popup closes.
- Widget checks: `up`, `right`, `pageup` and `pagedown` keys; the web driver reads a range input's value text (spin
  buttons, sliders).
- `parallax-widgets` navigation chrome (docs/widgets-navigation.md, docs/widgets-tabs.md): `AppBar` (title as a
  heading, actions, a back button popping a parallax-motion `Navigator`, a large title collapsing as a linked
  `ScrollHandle` scrolls: `ScrollBehavior::Pinned`, `EnterAlways`, `ExitUntilCollapsed`; scrolled-under tint; top
  safe area), `TabBar` (icon, label and badge items, a tab list for the keyboard and screen readers, re-selection,
  hide on scroll, `rail(true)` for a navigation rail; bottom safe area) with `TabStacks` (one navigator per tab,
  each kept while hidden; re-selecting the shown tab pops it to its root), `Tabs` (tab list and panels, automatic
  or manual activation, arrows, Home/End and RTL, a sliding indicator, a scrolling row) and `SegmentedControl`
  (radio group semantics, a sliding thumb dragged across segments by mouse or finger). Each has its
  `<Widget>Part`, `<Widget>Motion` and slots. Theme: `size.nav` (`NavMetrics`), `motion.indicator`,
  `motion.bar`; styling state `State::ScrolledUnder`.
- examples/widgets: a Navigation screen and its check rows.
- `cargo-parallax`: macOS Developer ID signing and notarization, ported from Tauri's bundler: `[macos]
  signing_identity` (hardened runtime, secure timestamp, nested code signed inside out, optional `entitlements`),
  `build macos --notarize <keychain profile>` or `[macos] notarize = { keychain_profile = "…" }` (ditto zip,
  `notarytool submit --wait`, its log on rejection, `stapler staple`, `stapler validate`, `spctl --assess`),
  `[macos] dmg = true` (signed and notarized with the app), `build macos --dry-run` to print the steps. Ad-hoc stays
  the default. Only certificate and keychain-profile names are read, never credentials. docs/cli-macos-signing.md.
- `parallax-android`: a node's author id (`accessibility_id`) is its `AccessibilityNodeInfo` resource id, as
  Flutter's semantics identifier, so uiautomator and Espresso find it.
- Groups with headers and dividers, descriptions, icons, `render_item` rows with ellipsis, a check on the chosen
  option, `set_loading` (a loading row; the listbox reads busy), `cleanable` (a touch-sized clear button),
  `menu_width`, `menu_max_height`; only the visible rows are built (GPUI's `uniform_list`). The list's height follows
  the room beside the trigger and it flips above it (the overlay layer). Right-to-left layout mirrors trigger and rows.
- `Select`: `selected_value`/`set_selected_value`, Space within a type-ahead search types a space, `description`,
  `invalid` + `error`, `required`, `render_value`. `Combobox`: `set_items`, `set_selected_index`,
  `set_selected_value`, `clear_selection`, a finger's tap on the field opens the list, a touch-sized caret.
- Screen readers: `has_popup` listbox, `controls` the listbox, a combobox's `autocomplete` list, and its highlighted
  option announced through patch 0109's active-descendant claim.
- Styling (docs/widgets-styling.md): `SelectPart` part and `State` part-state styles and `SelectMotion` (open, close,
  highlight) overrides on both; `render_value` slot on `Select`.
  docs/widgets-select.md, docs/widgets-select-parity.md.

### Changed

- Every published crate is version 0.4.0 (the 0.4 line).
- `parallax-platform`, `parallax-android`, `parallax-ios` and `parallax-web` expose only what apps and plugins use;
  every public item is documented (`#![warn(missing_docs)]`). The list, and what is hidden: docs/api-surface-core.md.
- `parallax-widgets`, `parallax-motion`, `parallax-ext`: a deliberate public surface. Every public item is documented
  (`#![warn(missing_docs)]`); internals apps never needed are crate-private; types that will grow are
  `#[non_exhaustive]`; every widget names its screen-reader label `accessibility_label`.
- cargo-parallax: the Gradle project takes its Java from every package's `[package.metadata.parallax.android]`;
  `parallax-android` declares its own `java/` and keep rules that way, so cargo-parallax 0.4 needs
  `parallax-android` 0.4 (the crates move in lockstep; an older `parallax-android` fails with `AndroidJavaMissing`).
- From upstream: text truncation keeps grapheme clusters whole; each glyph is placed from an anchor when a line is
  painted; color glyphs are detected from font tables; the sprite atlas frees image and animation textures
  (`Window::has_image_frame_atlas_entry` new); `BoundsTree` (hit testing) is self-balancing; a tooltip no longer
  shows over the wrong element after scrolling.
- From upstream, web: transparent window backgrounds are honoured on WebGPU (`set_background_appearance`).
- From upstream, Windows: tab stops every four spaces (as on Apple); pop-up windows draw no system border.
- From upstream, wgpu: running out of memory while configuring the surface no longer panics.

**Gate 8 widgets and fixes (written for a 0.3.1 that was never published; they ship in 0.4.0)**

- `Date` and `DateTime` are now aliases of one `Picked<T>` (`Picked<civil::Date>`, `Picked<civil::DateTime>`); the
  variants and methods are unchanged, `DateTime` gains `is_active`, `is_in_range`, `is_single`, and `format`
  returns `None` for a format that doesn't fit instead of panicking.
- `SelectEvent::Change` and `ComboboxEvent::Change` carry `Option<usize>` (`None`: the choice was cleared);
  `ComboboxEvent::Query(text)` reports each user edit. `SelectState::set_items` takes the window and keeps the
  choice by value (`SelectItem::value`, the label by default); `select_list::transition` takes a loading flag.
- An empty select or combobox list no longer opens a blank box (React Aria); hover no longer scrolls the list.
- A combobox follows React Aria's text rules: emptying the field clears the choice, leaving it (or Enter while
  closed) reverts edited text, or with `allows_custom_value(true)` keeps it and clears the choice. The default
  filter is `contains` (was a prefix match); `with_filter` takes any function.
- `parallax-widgets` `text_field`: the old `Backspace`, `Delete`, `Left`, `Right`, `Home`, `End`, `SelectAll` and
  `Submit` actions are replaced by one `keys::Command` action (breaking; nothing is published yet);
  `TextFieldEvent` gained `Focus` and `Blur`. `text_field::bind_keys` now runs first in `parallax_widgets::init`, so
  a combobox's arrows still move its list.
- `parallax-widgets`: one rule each, shared by every widget. Moving a highlight (`roving::step`: radio groups gain
  Home and End); type-ahead (module `type_ahead`: a repeated letter cycles in menus and the virtual list too, as in a
  select; `TypeAhead::push` and `is_typing` take the widget's window, `select_list::TYPE_AHEAD_TIMEOUT` and
  `virtual_list::TYPE_SELECT_TIMEOUT` became `type_ahead::LISTBOX_TIMEOUT` / `GRID_LIST_TIMEOUT`); a touch's hover
  and press (a pen hovers like a mouse everywhere, React Aria's `useHover`; a pen's tap takes the touch path in the
  segmented control and combobox); Flutter's `Dismissible` (`swipe::Dismiss`, theme `lists.swipe_dismiss` replacing
  `full_swipe_fraction` and `swipe_fling_velocity`, and `feedback.toast.swipe_dismiss`; `toast::swipe_end` and
  `SwipeEnd` are gone): a list row's full swipe now also needs a fling mostly along the row, and a fling back
  returns it; RTL flips (`swipe::physical_right`, `side_on` and `Swipe::rest` take a `LayoutDirection`).
- `parallax-widgets` styling: every widget's `.part`, `.part_state` and `.motion` have one signature
  (`state_style::stylable!`); `.motion` takes `Fn` (was `FnOnce` on most widgets) and `Customize<T>` is
  `Rc<dyn Fn(T) -> T>`; `Tooltip`, `VirtualList` and `ListSection` gain `.part_state`. `PartStyles::then` and
  `forward` layer and carry part styles. A list row's own styles now layer state by state with the list's.
- `parallax-widgets` combobox: the focused text field is the combobox node (`Role::EditableComboBox`, expanded,
  has-popup, autocomplete, controls); the wrapper takes no role (`SelectRoot::semantics` / `ComboboxRoot::semantics`,
  `Semantics::{Root, Input}`). Web semantics maps `EditableComboBox` to a text field.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- A screen reader's Click on a control scrolled out of view now runs it: GPUI first scrolls it into view through
  every scroll view around it, then presses it (patch 0124, `parallax-gpui*`), inside a cached view too, and asks
  for the frame that shows it.
- Narrator opens and closes popup triggers (menu button, select, popover, date picker, dialog and sheet openers):
  an `Expand` or `Collapse` no listener takes is a `Click` on the node (patch 0127, `parallax-gpui*`), and a
  popup button without an open state (a dialog opener) has UIA's Invoke (`parallax-accesskit-windows` patch 0023).
- GPUI's macros keep paths already written through the facade: `#[parallax::gpui::test] fn t(cx: &mut
  parallax::gpui::TestAppContext)` and a derive with `T: parallax::gpui::IntoElement` no longer turn into
  `parallax::parallax::gpui` (patch 0123).
- `parallax-widgets` toasts: the stack occludes what it covers, so a click on a toast over a native view (a web
  view, an iframe) or over app content stays on the toast.
- cargo-parallax: an edited plugin Swift or Objective-C file is relinked into the iOS app (the objects are named by a
  hash of their sources, so cargo sees new link arguments); an Objective-C file named `swift.m` no longer overwrites
  the Swift object; a plugin path with `--` no longer breaks the Android manifest's comment; an app whose plugins have
  no iOS code builds for any iOS target; a crate with an unrelated `[package.metadata.parallax]` table (no `android`
  or `ios` key) is ignored instead of failing every build; `new --plugin` refuses Java and Swift keywords (`new`,
  `class`, `func`), which would not compile as the Java package or Swift module.
- VoiceOver reaches a button inside a control with a value or actions (a select's Clear) and lands on a labelled
  node with a button in it (a toast and its close button): `parallax-ios` shows such a node beside its children, as
  Flutter's `SemanticsObjectContainer` does.

**Gate 8 widgets and fixes (written for a 0.3.1 that was never published; they ship in 0.4.0)**

- `parallax-widgets` time and date fields on iOS: a tap opens the on-screen number pad and typing reaches the
  segments (they reported no document to UIKit's text input, which showed no keyboard and dropped every digit).
- `parallax-widgets` context menu: a long press on a nested context menu or on a text field inside one no longer
  opens the outer menu; a long press on an element covered by another (a dialog) no longer opens its menu;
  Shift+F10 in RTL opens at the element's right edge; a second right click or Shift+F10 on an open menu gives focus
  back to the element, not the old menu; opening hides the element's tooltip. Menus: the highlight leaves with the
  pointer.
- Fork (patch 0111): a scroll view's own `on_scroll` listeners hear the scrolls it takes again, so a bottom sheet's
  body drag grows a medium sheet before the body scrolls; scroll chaining is per axis, so a vertical wheel or a
  near-vertical finger drag over a sideways strip (a long single-line field, tabs, a segmented control) scrolls the
  page around it. Patch 0109: two active-descendant claims in one frame log a warning (last wins) instead of
  panicking in debug builds.
- `parallax-widgets` bottom sheets: a finger dragging a sheet across its largest undimmed detent keeps dragging it
  (the sheet no longer becomes a new element as it turns modal), and below that detent Tab can leave it again
  (the focus trap is released).
- `parallax-widgets` text field: paragraph keys beside a character wider than a byte ("café": Ctrl+K before the é
  on macOS, Ctrl+Shift+Up after it elsewhere) and a triple click past a wide last character no longer panic; Up,
  Down and clicks never leave the caret inside a grapheme cluster; Ctrl+K at a paragraph's end on macOS deletes only
  the line break (NSTextView); an IME ending its composition (Android `finishComposingText`, macOS `unmarkText`)
  now applies the mask and max length; `share` never sends a secure field's text; a secure field is always one
  line (`multi_line` is not in effect while it is secure, Flutter's `obscureText` ⇒ `maxLines == 1`).
- `parallax-widgets` date field: typing a year over 29 February no longer loses the 29th; the day is kept inside its
  month once an entry is committed, never while a segment is half-typed (React Aria).
- `parallax-widgets` calendar: a range can no longer span a disabled day (React Aria's default); `Matcher::is_match`
  checks every day of a range. On the web, Enter in the calendar (day, month and year views, and inside a date
  picker) picks again: gpui_web's Enter has no `key_char`, which the calendar misread as an IME composition.
- Navigator: a screen reader no longer reaches the pages under the top route (they were invisible but stayed in the
  accessibility tree). As Flutter's `ModalBarrier` + `Offstage`, only the top route is in the tree, from the frame
  it is pushed until it has popped; the pages under it are marked hidden. Pages stay painted through transitions.
- Navigator: focus follows the top route. Each route has a focus scope (`navigator::FocusScope`, new): a push
  moves focus to the new page's first control (the page itself when it has none), a pop gives the page below the element it had
  focused, a cancelled back swipe leaves focus where it was. Focus moves only while it is in the navigator or
  nowhere (`navigator::may_move_focus`, new). Before, focus stayed on the covered, unpainted page, so typing went
  nowhere. A page's element state is now keyed by its route (each page's root has an element id).
- `parallax-widgets` `TabStacks`: each tab is a focus scope; switching tabs while focus is in the shown tab moves
  it to the other tab's last focused element or first control (focus on the tab bar stays there).
- Web: Enter and Tab carry a `key_char` ("\n", "\t", as on macOS; patch 0122), so GPUI no longer reads every Enter
  and Tab as an IME composition; neither is inserted as text.
- Web screen readers: a combo box is named by its label and shows its value as its content (APG's select-only
  combo box) instead of "Fruit Cherry"; custom action buttons are the row's siblings, no longer buttons nested in a
  `role="button"` row, which browsers may prune.
- Widget checks (`scripts/widgets-checks.sh`): `--device` and `--browser` flags replace the positional device and
  browser (check filters always follow the target); `--port` survives the Wayland/X11 re-run; X11 clicks land where
  aimed (the Weston harness ends each pointer event with a frame).
- `parallax-widgets`: Tab or Shift+Tab in an open menu, select or combobox inside a modal dialog no longer moves
  focus to the page behind it; a context menu mounted open places itself at its element, not at the window's
  corner; a popup's side check leaves room for its offset; an armed Material pull to refresh dragged back past the
  top stays armed until release (Flutter's `_checkDragOffset`); the virtual list's Shift range follows a reordered
  row and starts over on new data, and Select All reports only a change.

### Migration

**Dependencies and paths**

- Depend on `parallax` only. Replace direct dependencies: `gpui = { .., features = ["test-support"] }` in
  `[dev-dependencies]` becomes `parallax = { .., features = ["test-support"] }` (tests: `#[parallax::gpui::test]`);
  `gpui_linux` / `gpui_windows` become `parallax::linux` / `parallax::windows`. Apps that still name
  `parallax-gpui*` directly move their `=` pins to `0.3.16-parallax.0.zed.20261203.1.g0ad6d70`.
- `parallax::parallax_widgets`, `parallax_motion`, `parallax_platform`, `parallax_ext`, `parallax_android` and
  `parallax_web` are deprecated: use `parallax::widgets`, `motion`, `platform`, `ext`, `android`, `web`. They still
  compile; rustc warns only on `use parallax::parallax_widgets;`-style imports, so search for `parallax::parallax_`.
- Drop `use parallax::gpui;` added only for `actions!` and derives; write `parallax::gpui::actions!` or use the
  prelude.

**GPUI (Tier B, from the sync and fork patches)**

- `parallax::gpui::TouchEvent` and `BackGestureEvent` are `#[non_exhaustive]` (fork patch 0126), so later fields
  are not breaking. `TouchEvent { id, phase, position, ..Default::default() }` becomes
  `TouchEvent::new(id, phase, position)` plus `with_device`, `with_force`, `with_predicted_position`,
  `with_time_stamp` for the rest; `BackGestureEvent { phase, start_position, progress, source }` becomes
  `BackGestureEvent::new(phase, start_position, progress, source)`. Patterns need a trailing `..`.
- `GestureTuning` is `#[non_exhaustive]` (patch 0125). Before: `GestureTuning { touch_slop: px(12.),
  ..cx.gesture_tuning() }`. After: `let mut tuning = cx.gesture_tuning(); tuning.touch_slop = px(12.);`, then
  `parallax::set_gesture_tuning(cx, tuning)`.
- `LineWrapper::should_truncate_line` (returned the cut index) is now `truncation_range`, returning the byte range
  the truncation affix replaces (grapheme boundaries, so emoji and combining marks are never split): call
  `truncation_range` and replace that range.
- `PlatformAtlas` gains two required methods, `remove_where` and `texture_bytes` (upstream's sprite-atlas leak
  fix): only code implementing its own GPUI platform atlas implements both.
- GPUI no longer depends on Zed's `collections` crate: its maps are `gpui_util::collections::{FxHashMap,
  FxHashSet}` (the same types as before; `collections::HashMap` was an alias of `FxHashMap`). Code that imported
  `parallax-gpui-collections` for GPUI's map types imports them from `parallax-gpui-util` instead.
- Native views: a GPUI element painted over a native view keeps the mouse from it only if it blocks the mouse
  (`occlude`, `block_mouse_except_scroll`), on every target (upstream `48293a7`); before, any hitbox did, so a
  scrollbar's hover area kept clicks from a web view under it. Elements over a view that don't block hear no
  mouse moves or scrolling there. Add `.occlude()` to an overlay that must take presses over a view.

**Core crates**

- `Behaviour`, `SelectionRules` and `Haptics` are `#[non_exhaustive]`. Read a row, or change a copy:
  `let mut row = parallax::platform::behaviour::current_behaviour()?; row.min_touch_target = px(44.);`. Struct
  literals and `..row` updates no longer compile outside `parallax-platform`.
- `parallax_platform::Error`, `parallax_android::Error` and `parallax_ios::Error` are `#[non_exhaustive]`: a
  `match` on them needs a final `_` arm. `parallax_android::Error::OneWindow` and `AddFonts` (deprecated, never
  constructed since 0.1.9 and 0.1.3) are removed.
- The platform table is private: `parallax_platform::{TABLE, Row, Status, lookup}` leave the API, and
  `Status::NotYet` (no row used it) is removed. Use `CURRENT_TARGET` and `current_platform`.
- `parallax_platform::behaviour::detect_operating_system` is private (the web's host detection;
  `current_behaviour` runs it).
- Hidden (`#[doc(hidden)]`, outside semver): `parallax_platform::web_platform`, `Behaviour::retune` and
  `TuningSource` (the facade's); `parallax_android::{android_main!, on_load, TouchSlopChanged, current_platform}`
  (apps write `parallax::android_main!` and call `parallax::platform::current_platform`); `parallax_web::semantics`
  and `parallax_web::Semantics` (use `set_semantics_mode` and `SemanticsMode`; `parallax::run` installs the tree);
  `parallax_ios::{Adapter, SubclassingAdapter, QueuedEvents}` and its objc2 re-exports (`host_factory` stays).

**Widgets, motion and ext**

- `#[non_exhaustive]` (new variants and fields become additions, not breaks). A `match` on one of these enums
  outside the crate needs a `_ =>` arm; a struct is built from its preset or constructor, then its fields assigned
  (no struct literal, no `..preset` update syntax).
  - `parallax-widgets` enums: every `<Widget>Part` (`ButtonPart` … `TextFieldPart`, `TogglePart`, `FieldPart`,
    `SelectPart`), `State`, every `<Widget>Event` (`TextFieldEvent`, `SliderEvent`, `CalendarEvent`,
    `DateFieldEvent`, `DatePickerEvent`, `TimeFieldEvent`, `ComboboxEvent`, `SelectEvent`, `VirtualListEvent`),
    `Error`, `CloseReason`, `ToastCloseReason`, `Accessory`, `ButtonVariant`, `CalendarItemKind`, `Status`,
    `ToastIcon`, `Material`, `SpinnerLook`, `SkeletonEffect`, `RefreshStyle`, `RefreshState`, `Life`.
  - `parallax-widgets` structs: `Theme` and every token group (`ColorTokens`, `SizeTokens`, `ControlMetrics`,
    `DialogMetrics`, `NavMetrics`, `ToggleMetrics`, `RadiusTokens`, `ShadowTokens`, `MotionTokens`, `MaterialTokens`,
    `StatusColors`, `FeedbackTokens`, `FeedbackMotionTokens`, `ToastTokens`, `ProgressTokens`, `SpinnerTokens`,
    `SkeletonTokens`, `BadgeTokens`, `ListTokens`, `RefreshRule`, `Dismiss`); every `<Widget>Motion` (built by
    `from_theme`); `SelectItem` (`SelectItem::new` and its builders); the values widgets hand out (`ButtonColors`,
    `ResolvedPosition`, `DayCell`, `SegmentCell`).
  - `parallax-motion`: `Error`, `NavigatorEvent`, `ControllerEvent`, `MotionKind`.
  - Before: `theme.size.controls[i] = ControlMetrics { height, padding_x, gap, font_size };` After:
    `let mut m = theme.size.control(ControlSize::Medium); m.height = px(48.); theme.size.controls[i] = m;`.
    Before: `match reason { CloseReason::Confirm => a, CloseReason::Cancel | … => b }` After:
    `match reason { CloseReason::Confirm => a, _ => b }`.
- Renamed (the old name stays one line as a `#[deprecated]` shim): `.label(…)` → `.accessibility_label(…)` on
  `Popover`, `Card`, `List`, `ScrollView`, `VirtualList`, `AvatarGroup`, `ToastConfig` and menus (`MenuBuilder`:
  `DropdownMenu`, `ContextMenu`), as on every other widget. Field labels shown on screen (`TextField`, `Select`,
  `Combobox`, `DatePicker`, `TimeField`, `DateField`) keep `.label`.
- Moved: `parallax::widgets::text_field::keys::Chord` → `parallax::widgets::text_field::Chord`.
- No longer public (crate-internal; use the replacement):
  - `SelectRoot`, `ComboboxRoot`, `Semantics` (modules `select_root`, `combobox_root`): use `Select` and `Combobox`.
  - `GlobalState`, `DeferredPopover`: popups register themselves (`Popover`, `Popup`, menus, selects).
  - `PartStyles`, `Customize`: use each widget's `.part`, `.part_state` and `.motion`.
  - Module `type_ahead` (`TypeAhead`, `type_ahead`, `MENU_TIMEOUT`, `LISTBOX_TIMEOUT`, `GRID_LIST_TIMEOUT`, also
    re-exported from `select_list`): menus, selects and virtual lists run it.
  - Module `reorder` (`Reorder`, `Shift`, `landing`, `edge_scroll`, `filled`, `Slots`, `OnReorder`, `ReorderState`,
    `MoveRowUp`, `MoveRowDown`): use `ListSection::on_reorder` and `VirtualList::on_reorder`.
  - The select list's state machine: `select_list::{PAGE_SIZE, matches, Target, ListPopup, ListInput, transition,
    resolve, Line, lines}` (and the root's `ListInput`, `ListPopup`, `Target`): use `Select`, `Combobox` and
    `SelectItem`; filters stay public (`Filter`, `contains`, `starts_with`).
  - The toast queue: `toast::{ToastManager, PauseReason, Pushed, stack_geometry}`: use `Toasts`.
  - Swipe and scrollbar geometry: `Swipe` (also at the root), `swipe::{SwipeGeometry, Settle, physical_right,
    side_on}`, `scrollbar::{wants_visible, ThumbGeometry, page_toward}`: use `SwipeAction` and `Scrollbar`.
  - Pull to refresh's inputs: `RefreshInput`, `RefreshEffect`, `RefreshState::next`; `RefreshState` stays public
    (an indicator slot reads it).
  - `avatar::{initials, group_split}`, `virtual_list::Move`, `text_field::keys` (`Family`, `Unit`, `Command`).

**cargo-parallax and plugins**

- Run cargo-parallax 0.4 with `parallax-android` 0.4 (they move in lockstep); nothing else changes for apps.

**Gate 8 widgets (changes since 0.3.0, written for a 0.3.1 that was never published)**

- `parallax-widgets`: `Button::styles` and `ButtonStyles` are gone: `.styles(|s| s.selected(f).disabled(g))` becomes
  `.part_state(ButtonPart::Surface, State::Selected, f).part_state(ButtonPart::Surface, State::Disabled, g)`.
  `ResolvedPosition` has a new field, `available`. `Popup` places by side and flips (its `anchor` names the side
  and alignment) instead of clamping a corner. `TooltipLayer::shown_text` takes `cx`.
- `parallax-widgets` dates: `DatePickerEvent::Change` carries a `DateTime` (its `.date()` is the old value);
  `DatePickerState::clear` takes the window; `DatePicker::calendar` and `value` take `Fn` closures (`value` gets a
  `DateTime`); `DatePickerState::date()` takes no `cx`; `CalendarState::month_days` and `days` take the
  first day of the week; `prev_month` / `next_month` return whether they moved; a day cell's accessible name is its
  full date, not its ISO string.
- `parallax-widgets`: `Theme` has a new field, `lists` (`ListTokens::neutral(target)`), and `MotionTokens` three,
  `swipe`, `refresh_snap` and `refresh_dismiss`: a theme built field by field sets them (`Theme::neutral` does).
- `parallax-ext`: `TextFieldA11yExt::text_field_a11y` takes an `Editing` after `lines`: pass
  `Editing::Editable` for the old behaviour. A read-only node is `read_only` and offers only `SetTextSelection`;
  a disabled one is `disabled` and offers no editing action.
- `parallax-platform`: `Behaviour` has new fields, `max_length` and `composing_undo` (`ComposingUndo`, Flutter's
  `shouldChangeUndoStack`); code building a row by hand sets them.
- `parallax-widgets`: `CursorBlink` is an enum, `Steady | Blinking { interval, idle_timeout }`: `CursorBlink::steady()`
  becomes `CursorBlink::Steady`; `interval()`, `idle_timeout()` and `is_steady()` are gone (match the variant).
  `blinking(Duration::ZERO)` is `Steady`.
- `parallax-widgets`: `ToggleStyles` and `.styles(…)` are gone: `.styles(|s| s.checked(f))` becomes
  `.part_state(TogglePart::Indicator, State::Checked, f)` (likewise `mixed` → `State::Mixed`, `disabled`). `SizeTokens::toggles`
  is one row per `ControlSize` (read `size.toggle(size)`). The toggles' `size(ControlSize)` shadows `Styled::size`, as
  `Button`'s does: size the box with `w`/`h`. A toggle's children sit in one label box (`TogglePart::Label`).
- `parallax-widgets` menus: `label`, `accessibility_id` and `items` on `DropdownMenu` and `ContextMenu` moved to
  the `MenuBuilder` trait (import it, or `parallax_widgets::*`). `SizeTokens` has `menu_max_width` and
  `menu_max_height`; code building it by hand sets them.

## [0.3.0] - 2026-12-02 — Gate 7: motion library

Motion (ROADMAP.md, Phase 7), opening the v0.3.x line: the new `parallax-motion` crate, re-exported by `parallax`, with
Flutter's curves, tweens, `AnimationController` and page stack, flutter_animate's chains, React Native Reanimated's
springs, decay, presets and layout transitions, implicit and shared-element (hero) transitions, per-platform page
transitions and back navigation from every platform (Android predictive back, iOS's edge swipe, the browser's back
button); the motion demo draws no frame while idle on every target. Fork `parallax-gpui*`
0.3.15-parallax.0.zed.20261128.5.gec7624f (patches 0096–0101) and `parallax-accesskit-*` published with it. Crates:
`parallax`, `parallax-platform`, `parallax-android`, `parallax-ext`, `parallax-web`, `parallax-ios`, `parallax-motion`
(new) and `cargo-parallax` 0.3.0.

### Breaking changes and migration

- Android 13+: cargo-parallax's manifest sets `android:enableOnBackInvokedCallback`, so the back key no longer
  reaches the view; it reaches the app only while something calls `window.set_framework_handles_back(true)` during the
  draw (the navigator does while it paints). Migration: an app that claims back with `on_back_gesture` without a
  navigator calls it every draw while it does (Flutter's model; [docs/android-keys.md](docs/android-keys.md#back)),
  or back finishes the Activity.
- Escape is not a back key: the navigator goes back on the platform's Back key, the mouse back button and the
  platform's back gestures only (Flutter's rule). Migration: an app that wants Escape to go back binds it, as
  `examples/motion` does.
- Reanimated's entering and exiting presets take `.duration(Duration)` and `.delay(Duration)`, not Reanimated's
  milliseconds. Migration: `FadeIn.duration(Duration::from_millis(300))` where Reanimated has
  `FadeIn.duration(300)`.

### Added

- Per-platform page transitions (ported from Flutter 3.50.1), `parallax_motion::transitions`: `PageTransition::{Cupertino, Zoom, FadeForwards, FadeUpwards, PredictiveBack}` (iOS slide with parallax, edge shadow and barrier; Android 10 zoom; Android 14 fade forwards; Android 8 fade upwards; Android predictive back, which shrinks and shifts the page under a system back gesture). The behaviour table gains `page_transitions` per target (Android predictive back, iOS and macOS Cupertino, Windows and Linux zoom, the web its host's); `parallax::run` and `android_main!` set it as every navigator's default and bind the platform's Back key to the navigator's back. Override per navigator (`Navigator::set_page_transitions`) or route (`Route::page_transition`, `Route::back_gesture`). The navigator blocks input to routes below a route's modal barrier and to routes while they pop or a back gesture runs; iOS's edge swipe is left to UIKit on a route that cannot pop; `Navigator::set_text_direction(Rtl)` mirrors Cupertino's slides and edge drag. `RouteContext`'s animations are now `RouteAnimation` (value, status, direction) and its `back_gesture` a `PopGesture`. The motion demo's Pages screen has a picker to try each transition. See [docs/motion-page-transitions.md](docs/motion-page-transitions.md).
- `parallax-motion` (new crate, re-exported by `parallax`), curves and tweens (ported from Flutter 3.50.1): the
  `Curve` trait (any `Fn(f32) -> f32` is one, `curve.easing()` plugs into GPUI's `Animation::with_easing`), every
  `Curves::*` constant, `Cubic`, `ThreePointCubic`, `Interval`, `Split`, `Threshold`, `SawTooth`, `FlippedCurve`,
  `Bounce`, `Elastic`, `CatmullRomSpline` / `CatmullRomCurve`; `Lerp` for `f32`, `i32` and GPUI's geometry, length
  and colour types; `Animatable`, `Tween`, `ReverseTween`, `StepTween`, `ConstantTween`, `TweenSequence`, `chain`.
  See [docs/motion-curves.md](docs/motion-curves.md).
- `parallax-motion` motion values: `Motion<T>`, an animated value that retargets mid-flight and keeps its velocity,
  driven by `Timing` (any curve), `Spring` (React Native Reanimated 4.8's `withSpring` config and presets on GPUI's
  spring), `Decay` (Reanimated's `withDecay` on Flutter's friction and bounce simulations), a gesture's release
  velocity (`track` / `release`, measured by GPUI's velocity tracker), any `gpui::physics::Simulation`, or the app's
  own `Driver`; Flutter's `AnimationController` (forward, reverse, toggle, animate to/back, repeat, fling, animate
  with a simulation, status events) and `CurvedAnimation`; `sample(window, cx)` ticks on window frames only while
  something moves (no idle frames); `div().with_motion(&entity, …)`; `ReduceMotion` (System, Always, Never) obeys the
  OS setting through one table, `MotionKind::reduced` (each kind of animation jumps or runs faster: `Reduced::Jump`,
  `Reduced::Faster`; `with_kind` picks a row), read by `ReduceMotion::reaction`; `AnimationStatus::reversed`. Invalid
  spring configs skip to the target, a decay with a deceleration outside 0..1 stops, and controller targets that are
  not finite or a repeat period of zero are `Error`s. See [docs/motion-values.md](docs/motion-values.md).
- `parallax-motion` page stack (`navigator::Navigator`), ported from Flutter's `Navigator` core: push, pop with a
  typed result (a future), push replacement, push and remove until, replace, pop until, remove; routes on
  `AnimationController` with the next route's animation as secondary, opaque and maintain-state rules; pop guards
  (`can_pop`, `on_pop_invoked`); back from Android's back key, iOS's edge swipe, Cupertino's edge drag (opt-in,
  released along `fastEaseInToSlowEaseOut`), a keyboard's Back key and the mouse back button (Escape is the app's to
  bind, as in Flutter)
  ([docs/motion-navigator.md](docs/motion-navigator.md)).
- `parallax-motion` chains as data (`parallax_motion::chain`, ported from flutter_animate 4.5.2): `.animate(id)` on
  any element, rows with inherited delay, duration and curve, `then()`, fade, slide, move, uniform scale, tint, shake
  and custom effects, the `Effect` trait, `on_play` / `on_complete` / `auto_play` / `animate_delay` / `target` /
  `value` / `repeat` controls, `AnimateList` / `animate_list` for staggered lists; React Native Reanimated 4.8's
  entering and exiting presets (`FadeIn`, `SlideInLeft`, `ZoomOut`, `BounceIn`, … with `.duration(Duration)` and
  `.delay(Duration)` (`BaseAnimationBuilder`, shared with the layout transitions), `.springify()`, `.easing()`,
  `.with_initial_values()`) as chains; `Presence`, which keeps a removed child while
  its exiting chain plays. See [docs/motion-chains.md](docs/motion-chains.md).
- `parallax-motion` implicit animations (ported from Flutter 3.50.1's `implicit_animations.dart` and
  `AnimatedSize`, and React Native Reanimated 4.8's layout transitions): `window.animated(key, target, transition,
  cx)` and `Implicit<T>` animate a value to each new target from where it is (a spring keeps its velocity),
  `Phase::Ended` as `onEnd`; `.layout(id, transition)` paints an element moving to its new layout with
  `LinearTransition` (`.springify()`), `SequencedTransition`, `FadingTransition`, `JumpingTransition`,
  `CurvedTransition` or `EntryExitTransition`; `.animate_size(id, transition)` animates a box to its child's size;
  `Edges<Pixels>` and `Corners<Pixels>` are motion values. See [docs/motion-implicit.md](docs/motion-implicit.md).
- `parallax-motion` shared-element (hero) transitions, ported from Flutter's `Hero` and `HeroController`: `Hero` with
  tags per route, flight shuttle and placeholder builders, curves, flights on back gestures
  (`transition_on_user_gestures`), flights retargeted by a push or pop mid-flight; every `Navigator` flies them
  (`set_hero_controller`); Material's `MaterialRectArcTween` paths; `Error::DuplicateHeroTag`. Reduce motion: no
  flight. See [docs/motion-hero.md](docs/motion-hero.md).
- Back navigation from the platforms for the page stack: Android 13+'s back callback, ported from Flutter's
  FlutterActivity, registered only while the app handles back (the system's back-to-home animation otherwise), with
  Android 14+'s predictive back progress moving the page ([docs/android-predictive-back.md](docs/android-predictive-back.md));
  the browser's back button pops the page on the web, through Flutter's single-entry browser history
  ([docs/web-history.md](docs/web-history.md)). `Window::set_framework_handles_back` (fork patch 0100) tells the
  platform, ORed over each draw; the navigator calls it while it paints. cargo-parallax's Android manifest sets
  `android:enableOnBackInvokedCallback` (migration above).
- `parallax_motion::Error`, the crate's one error enum (curves, tweens, controllers, the navigator, heroes).
- Fork patches for motion, fork revision 5 ([patch-list-motion.md](docs/patch-list-motion.md)): 0096–0098
  ([motion-layout-hooks.md](docs/motion-layout-hooks.md)) `Window::record_bounds` / `previous_bounds` /
  `recorded_bounds` (an element's bounds this frame and the frame before, under an app-chosen id, for layout and hero
  transitions), a public `Window::with_element_opacity`, `PaintTransform` and `Window::with_paint_transform` (scale
  and translate everything a subtree paints, on every renderer, with layout and hitboxes unmoved); 0099 makes GPUI's
  velocity tracker public (`gpui::VelocityTracker`); 0100 `Window::set_framework_handles_back` and 0101 the web's
  browser history (back navigation above).
- `examples/motion`, the motion demo (a screen per motion feature, on parallax-motion), and
  `scripts/motion-idle-check.sh`: Gate 7's check that it draws no frame while idle, run in CI on every target
  ([docs/motion-idle-check.md](docs/motion-idle-check.md)).

## [0.2.0] - 2026-11-29 — Gate 6: accessibility on every target

Accessibility (ROADMAP.md, Phase 6): GPUI's AccessKit tree reaches screen readers on Android, iOS, the web and the
desktop; core gains live regions, scrolling, native-view nodes, editable text fields and a whole tree at activation;
desktop fixes from an audit with AT-SPI and UI Automation dumps. Fork `parallax-gpui*`
0.3.15-parallax.0.zed.20261128.3.gec7624f (patches 0073–0095) and the new AccessKit fork crates
`parallax-accesskit-macos` / `-windows` / `-unix` / `-atspi-common` published with it. Crates: `parallax`,
`parallax-platform`, `parallax-android`, `parallax-ext`, `parallax-web` (new), `parallax-ios` (new) and
`cargo-parallax` 0.2.0.

### Breaking changes and migration

- Android: a text field's label is its node info's hint text, no longer its content description (Flutter's rule, as
  an `EditText` reads). Migration: UI tests that find fields by `content-desc` find them by position or hint.
- `aria_level` takes ARIA's level, counting from 1; GPUI hands AccessKit its 0-based level (fork patch 0091), and
  every adapter that speaks a level adds 1 again (web `<h1>`, UIA `HeadingLevel`). It was passed through, so Narrator
  read a level-1 heading as level 2. Migration: none for ARIA-style levels; code that passed AccessKit's 0-based level
  adds 1. Trees dumped with `Window::debug_a11y_tree_json` show AccessKit's 0-based level.
- A screen reader's `SetValue` on a node that only takes `Increment` / `Decrement` now steps it once toward the value
  (fork patch 0092, Flutter's web incrementable rule), so Orca and Narrator can change such counters. Migration: a
  widget that wants the raw value registers its own `SetValue` listener, which gets it unchanged.
- The fork's macOS and Windows backends use Parallax's AccessKit fork crates, `parallax-accesskit-macos` and
  `parallax-accesskit-windows` (`MIT OR Apache-2.0`, published with `parallax-gpui*`; fork patch 0090,
  docs/accesskit-fork-crates.md). Migration: none; an app that also depends on `accesskit_macos` / `_windows` itself
  gets two copies.
- The fork's Linux backend uses `parallax-accesskit-unix` on `parallax-accesskit-atspi-common` (fork patch 0095,
  AccessKit fork patch 0010), the same way. Migration: none; an app that also depends on `accesskit_unix` itself gets
  two copies.
- `aria_position_in_set` now takes ARIA's position, counting from 1, and an item's `aria_size_of_set` moves to its
  container, where AccessKit's adapters read it (fork patch 0080): screen readers on Windows and Linux announced a
  list's first item as "2" with no set size. Migration: code that passed AccessKit's 0-based index adds 1; set sizes
  can stay on each item.
- Password text is masked in GPUI's tree: a `PasswordInput`'s value and text runs read as one U+2022
  (`gpui::PASSWORD_MASKING_CHARACTER`) per character for every adapter and in `Window::debug_a11y_tree_json` (fork
  patch 0081, AccessKit #841 ported), always, also when the app sets the value after pushing the node and in a native
  view's grafted tree. Stricter than #841, whose "two different characters" rule left "a", "1111" and the first typed
  character readable. Migration: none; code that masked its own password nodes can stop.
- `App::text_scale_factor` is no longer 1.0 on Android (the system font scale), the web (the browser's font size,
  the root font size over 16 px, fork patch 0078) and iOS (Dynamic Type, fork patch 0083), and
  `on_text_scale_factor_change` fires there. Migration: apps that multiply text sizes by it get larger text where the
  user asked for it; check layouts at 1.3 and 2.0 (examples/hello does it, docs/os-settings.md).
- Licences: `parallax-android` is now `Apache-2.0 AND BSD-3-Clause AND MIT` (AccessKit's Android adapter, ported) and
  ships `LICENSE-ACCESSKIT` and `LICENSE-ACCESSKIT-CHROMIUM`; the new `parallax-ios` is `Apache-2.0 AND (MIT OR
  Apache-2.0) AND BSD-3-Clause`. `parallax-ext`'s licence is unchanged.

### Added

- Core (fork patches 0074–0076, docs/a11y-core.md): `aria_live(Live)` on elements and `Window::announce(message,
  Assertiveness, cx)`, live regions and one-off announcements from Flutter's web engine; scroll containers (`div`
  overflow scroll, `uniform_list`, `list`) with an id and a role report their scroll position and range and take the
  screen reader's scroll actions, `SetScrollOffset` and `ScrollIntoView` (`uniform_list` takes `.role(…)` and the
  aria builders; `list` gets `.id(…)`, `.role(…)`, `.aria_label(…)`); native views in the tree, a placeholder node
  per view (`set_accessibility_label`, `set_accessibility_role`), `set_accessibility_tree` to graft the view's own
  tree (it returns `Result<(), InvalidGraft>`: a tree without its root, or naming a node it lacks, is refused),
  `on_accessibility_action`, and `PlatformWindow::a11y_native_views` for adapters (placeholders without a graft
  only). `gpui::LIVE_MESSAGE_DURATION` (300 ms) is public for hosts that write announcements out.
- GPUI's test platform plays a screen reader (`simulate_a11y_activation`, `simulate_a11y_action`,
  `a11y_tree_updates`; fork patch 0073), so apps can test their accessibility tree on the host.
- `parallax_ext::text_field_a11y`: any `EntityInputHandler` field becomes screen-reader editable (`SetValue`,
  `ReplaceSelectedText`, `SetTextSelection`, a text run per line, the selection). hello's text fields use it.
- `parallax-android`: TalkBack, Switch Access and uiautomator read GPUI's tree through AccessKit's Android adapter
  (`accesskit_android` 0.7.5, ported with the 0.25 line's fixes #841 password masking, #813, #795 live regions,
  #806/#807 sliders, #800, #803, #798): node infos, focus, click, scroll, increment and decrement, set progress, text
  selection, hover under touch exploration (docs/android-a11y.md).
- `parallax-android`: native views in TalkBack's reading order. A `View` (a WebView, a map) is read in its
  placeholder's place (`addChild(View)`, after Flutter's hybrid composition), hidden from accessibility while GPUI's
  tree has no placeholder for it; a `SurfaceControl` or `in_surface` view is read through a graft
  (`NativeView::set_accessibility_tree`), whose nodes TalkBack explores and activates like GPUI's.
- `parallax-android`: what AccessKit's adapter leaves unset, ported from Flutter's role configurators: headings,
  collection info for lists and their rows (from `aria_size_of_set` / `aria_position_in_set`), a text field's label
  and placeholder as its hint, the clickable flag, a menu as a `Spinner` that opens a popup, a progress bar's open
  ends, expanded state with expand and collapse (API 36), and `ACTION_SET_TEXT`. Flutter's `AccessibilityBridgeTest`
  cases run as host rows (docs/android-a11y-oracle.md).
- examples/native-view's `graft` option grafts a small page (heading, link, button) onto the first view, on every
  target, the one graft demo (docs/examples-native-view.md#accessibility); Linux's AT-SPI check and Android's dump
  table read it.
- `parallax-ios` (new crate): AccessKit's iOS adapter (`accesskit_ios` 0.1.2) ported to objc2 0.6 on GPUI's
  AccessKit 0.24 pin, with the later iOS fixes #782 live regions, #815 cursor is not focus, #839 key-value observing,
  #862 hit testing, #873 focusable containers.
- iOS: VoiceOver reads and drives GPUI apps. Fork patch 0082 hands gpui_ios's accessibility calls to a host and makes
  GPUI's view the accessibility container; `parallax-platform` builds the iOS platform with `parallax-ios` as that
  host, so every `parallax::run` app gets it. Text fields read and edit through UIKit's text input (Flutter's
  `TextInputSemanticsObject`), native views are read at their place in the tree, VoiceOver moving onto an element
  scrolls it into view, and Flutter's rules for radio buttons, sliders and hit testing apply (docs/ios-a11y-wiring.md,
  docs/ios-a11y-oracle.md). `scripts/ios-a11y-checks.sh` checks hello's elements through idb (docs/ios-a11y-checks.md).
- iOS: `App::text_scale_factor` follows Dynamic Type (Settings > Accessibility > Larger Text; Flutter's table), and
  `on_text_scale_factor_change` fires when it changes (fork patch 0083).
- Web: `parallax-web`'s semantics tree, Flutter's web engine semantics ported over GPUI's AccessKit tree, installed
  by `parallax::run`; screen readers turn it on through an "Enable accessibility" placeholder, and
  `parallax_web::set_semantics_mode(cx, SemanticsMode::On | Off | Auto)` forces it. Buttons, check boxes, radio
  buttons, switches, headings, images, sliders, scroll views, live regions and focus (docs/web-a11y.md). Fork patch
  0077 hands gpui_web's accessibility calls to a host and builds the tree on wasm.
- Web, the rest of Flutter's roles: text fields (the screen reader edits through gpui_web's IME mirror, labelled as
  the field), dialogs (modal, focusing their first focusable node), links, headers, tabs, tables, lists and list items
  (`aria-posinset` / `aria-setsize`), menus, alerts, status, progress bars, landmarks and forms; native views read in
  the tree's order through `aria-owns`, a grafted tree's nodes under its placeholder; the root takes the window's
  size (docs/web-a11y-roles.md). Fork patches 0085 (the IME mirror shares DOM focus with the semantics tree) and
  0086 (native views' placeholders and elements for the host).
- `parallax-platform::web_platform`: the web platform with a semantics host, which `current_platform` uses on wasm.
- hello has an accessibility screen (buttons, check box, switch, slider, headings, a 60-row list, text field, live
  counter, image, modal dialog) with stable node ids, and `examples/hello/a11y/expected.json`, the expected tree and
  actions every adapter is checked against (docs/examples-a11y.md).
- Desktop accessibility checks: `scripts/a11y-checks.sh` dumps and drives the tree through AT-SPI, UI Automation and
  AX, against recorded tables, and listens for announcements (docs/a11y-checks.md, docs/desktop-a11y.md).
- Native views on the desktop (fork patch 0093, docs/desktop-a11y-native-views.md): on macOS the view's `NSView` is
  read in place, at its placeholder; on Windows `gpui_windows::set_native_view_automation_provider` puts a view's
  UIA provider there (WebView2's does not fit yet); Wayland grafts reach AT-SPI (examples/native-view's `graft`).
- Accessibility activation answers with the window's whole tree, drawn on the spot, on Android, the web and GPUI's
  test platform (fork patch 0094, `PlatformWindow::a11y_draws_on_activation`): one-shot clients such as uiautomator without TalkBack read
  every node, not only the root, and a native view's graft follows before the next frame. macOS, Windows, iOS and
  Linux answer with the root and the next frame brings the rest, since their adapters ask from inside a borrow a
  frame takes again (docs/a11y-activation.md). Android CI dumps hello's accessibility screen with it.
- examples/hello scales its text by `App::text_scale_factor` and redraws on `on_text_scale_factor_change`, the demo of
  the text-scale hook on Android, iOS, the web and Linux.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- Review fixes before release (Wave 17): a focused native view's graft node is the tree's focus only once the
  adapter holds the grafted tree (AccessKit's consumer panicked, aborting inside JNI or `WM_GETOBJECT`), and a graft
  without its root is refused (`InvalidGraft`); Windows' UIA native-view calls and macOS's focus and hit testing
  call the foreign provider or `NSView` after releasing the adapter's tree, so a re-entering client no longer
  deadlocks or aborts, and a nested `WM_GETOBJECT` no longer panics; under TalkBack a hover over a stitched `View`
  goes to that View, the node it left gets its hover exit, and touch exploration ending no longer activates GPUI's tree;
  scroll containers whose content fits offer no scroll actions (Flutter); a web password field's DOM value is empty
  (Flutter); gpui_web's text-scale observer no longer leaks when observed twice; `scripts/sync-accesskit.sh` and
  `fork-crates.sh` work with BSD sed.
- Whether activation draws the tree on the spot is a property of each platform window
  (`PlatformWindow::a11y_draws_on_activation`, default false; true on Android, the web and the test platform), no
  longer a `cfg` that `test-support` also turned on: `cargo test` on macOS, Windows or iOS kept real adapters
  re-entering their borrow on activation (fork patch 0094).

- iOS: an unfocused password field reads as secure entry to VoiceOver (its stand-in text input says so).
- Web, touch browsers: a semantics element a screen reader focused after a text field no longer loses DOM focus to
  gpui_web's IME mirror 30 ms later (fork patch 0085).
- Security: a password field's text no longer reaches screen readers through AccessKit 0.24's adapters (UIA's Value
  pattern, AX's `AXValue`, AT-SPI's Text interface) (fork patch 0081, above).
- Linux: screen readers get the window's extents and every element's screen position (AT-SPI's frame had none,
  X11's screen coordinates were never set): GPUI now reports window bounds to AccessKit on every move and resize
  (fork patch 0079).
- Windows (AccessKit fork patches 0003-0006): headings say their level (UIA `HeadingLevel`); a list item's label no
  longer reports the list's set size; a clickable spin button can be invoked; a range without a maximum is no longer
  0..0 (ARIA's default for sliders, unbounded for spin buttons).
- macOS: live regions on labels and other non-value nodes are announced (AccessKit #782, AccessKit fork patch 0009).
- Linux (AccessKit fork patches 0011-0014): headings say their level (AT-SPI's `level` attribute, an h1 is 1); a list
  item's label no longer reads "of 3"; a disabled button is no longer read as available (AccessKit #788); a slider,
  scroll bar or progress bar without bounds is 0..100 (ARIA's default) instead of unbounded; a closed window no
  longer lingers in the tree when windows were activated out of order (AccessKit #821, patch 0016).

## [0.1.12] - 2026-11-28 — GPUI synced to Zed main ec7624f

Upstream sync: GPUI from Zed main `ec7624f` (2026-11-28) through the gpui-pre fallback (docs/vendor-zed.md; no
gpui-pre release after 0.3.14), fork `parallax-gpui*` 0.3.15-parallax.0.zed.20261128.1.gec7624f. All 72 patches
carried, none dropped (ROADMAP.md, Upstream notes). Crates: `parallax`, `parallax-platform`, `parallax-android`,
`parallax-ext` and `cargo-parallax` 0.1.12.

### Breaking changes

- Rust 1.100.0 is required (Zed's toolchain): GPUI now uses `std::mem::DropGuard`, stable only from 1.100.
  Migration: `rustup update`, or pin `1.100.0` in the app's `rust-toolchain.toml`.
- The fork crates are `0.3.15-parallax.0.zed.20261128.1.gec7624f` (a GPUI snapshot from Zed main, docs/vendor-zed.md),
  not `0.3.14-parallax.12`. New version scheme for Zed-main snapshots,
  `<next gpui-pre patch>-parallax.0.zed.<YYYYMMDD>.<revision>.g<rev>`: it sorts below the real gpui-pre fork of that patch (`0.3.15-parallax.1`) and snapshots sort by
  date (docs/gpui-fork-versions.md, checked by `scripts/fork-version-order.py`). Migration: apps that name
  `parallax-gpui*` directly move their `=` pins to the new version.
- `gpui_wgpu::WgpuContext::uses_webgl_instance_data` is now `uses_texture_instance_data`, and is true on any GL
  adapter without vertex and fragment storage buffers (native GLES too), not only WebGL2. Migration: rename the call.

### Added

- From upstream: `App::text_scale_factor` and `App::on_text_scale_factor_change` (`Platform::text_scale_factor`), the
  OS text scale on top of the window's scale; GNOME's on Linux, 1.0 on the other targets for now.
- From upstream: `Window::request_keyed_measured_layout`, which keeps a measured layout node across frames while its
  key is unchanged (layout nodes now persist across frames); `Animation::with_steps`; `App::is_read_without_view`.

### Changed

- From upstream, macOS 14+: frames are paced by the view's `CADisplayLink` instead of `CAMetalDisplayLink`; native
  views still present in step with their holes.
- From upstream, web: the canvas keeps its keyboard-free height while the software keyboard is up, so
  `WindowInsets::ime` reads the keyboard the same way on Safari, Chrome for iOS and pages that resize their content.
- From upstream, Windows: a window hidden by cloaking (switching virtual desktops) reports its visibility.

## [0.1.11] - 2026-11-28 — Gate 5: cargo parallax on every target (closes v0.1.x)

Wave 16 (Phase 5: tooling and docs), fork `parallax-gpui*` 0.3.14-parallax.12 unchanged (no patch changed). Gate 5
passed (docs/gate-5.md): from a clean checkout, `cargo parallax` runs the examples on Android (debug and R8 release),
the iOS simulator, the web (Chromium, Firefox), macOS, Linux and Windows, and every target has a getting-started page.
This release closes the v0.1.x line; v0.2.x (accessibility) is next.

### Breaking changes

- `cargo parallax run android --release` now installs a release-signed, R8-shrunk APK and needs an upload key
  in `[android.release]` (before, it put a release Rust library in a debug-signed APK). Migration: add the key
  (docs/cli-android-release.md), or drop `--release`.
- `cargo-parallax` is now `Apache-2.0 AND BSD-3-Clause` and ships `LICENSE-FLUTTER` and
  `LICENSE-FLUTTER-WEBSITE` (its Gradle, Xcode, web and macOS templates and its version rules are ported from
  Flutter). Migration: apps that list their tools' licences add Flutter's BSD-3-Clause notices.
- The examples' hand-written web `index.html` is gone; the web build is `cargo parallax run web` /
  `build web`. Migration: replace `wasm-pack build` + a static server with `cargo parallax run web`.
- The app's version now comes from `parallax.toml`'s `app.version`, defaulting to the Cargo package version (before,
  Android's `versionName` was a fixed `0.0.0`). Migration: set `app.version` in `parallax.toml` to ship another
  version than the crate's.
- Android `versionCode` follows Flutter: without `android.version_code`, the build number after `+` in `app.version`
  (else the crate version) is the `versionCode` (`1.2.3+45` → 45; none → 1). Migration: an app that relied on the
  old fixed `1` while its version has a `+N` sets `android.version_code = 1`.

### Added

- `cargo parallax build android [--release] [--apk|--aab]`: builds without installing; `--release` makes a signed App
  Bundle for Google Play (`--apk`: a signed universal APK). The key is `parallax.toml`'s `[android.release]`
  (`keystore`, `key_alias`); passwords come from `PARALLAX_KEYSTORE_PASSWORD` / `PARALLAX_KEY_PASSWORD` or a prompt,
  never a file, and are checked with keytool before the build (docs/cli-android-release.md).
- `cargo parallax run android` uninstalls and reinstalls when an install fails over a build signed with another key.
- `parallax-android` ships `proguard-rules.pro`, keeping the Java that Rust calls over JNI through R8.
- `cargo parallax run ios [--release] [--simulator <name|udid> | --device [<name|udid>]]` and `build ios [--release]`:
  the app's binary in an Xcode project from Flutter's iOS Runner template (iPhone and iPad natively, `app.icon` as
  the AppIcon set), `xcodebuild`, then `simctl` or `devicectl` installs and launches it with its log on the terminal.
  New `[ios]` keys: `team` (Apple team id for device runs; Xcode signs with its signed-in account) and `min_ios`
  (default 17.0). macOS only (docs/cli-ios.md).
- `cargo parallax run web [--release] [--port <n>] [--host <address>] [--open]` and `build web [--release]`: wasm32
  build, wasm-bindgen (its version checked against `Cargo.lock`), a host page and manifest from Flutter's web
  template, `wasm-opt` for `--release` when installed, a built-in development server. New `[web]` keys: `title`,
  `background`, `index`, `assets` (docs/cli-web.md).
- `cargo parallax run|build macos [--release]`: the app's bin in a real `.app` (Flutter's Info.plist template,
  `AppIcon.icns` from `app.icon`, ad-hoc `codesign`), run from inside the bundle with its logs on the terminal. New
  `[macos]` keys: `touch_native` (`NSIsTouchNative`, default `false`), `archs` (default `["arm64"]`; two make a
  universal binary), `codesign` (default `true`) (docs/cli-desktop.md).
- `cargo parallax run|build linux|windows [--release]`: `cargo run` / `cargo build` of the app crate; `run` or
  `build` with no target picks this machine's desktop.
- `parallax.toml`: `app.version` (default: the Cargo package version) feeds every target through Flutter's
  build-name / build-number rules (`1.2.3+4`: Android `versionName` 1.2.3, Apple `CFBundleShortVersionString` 1.2.3
  and `CFBundleVersion` 4); `android.version_code` sets `versionCode`.
- CI: seven `gate5-*` jobs run every target from a clean checkout through `cargo install --path crates/cli`
  (Android emulator, iOS simulator, web headless incl. `--release` with wasm-opt, macOS `.app`, Linux and Windows
  windows, release signing) (docs/ci-gate5.md, docs/gate-5.md).
- Docs for app developers: getting started overall and per target (docs/getting-started*.md: Android, iOS, web,
  macOS, Windows, Linux, each with prerequisites, the command that runs hello and common errors), guides to the
  touch → mouse rule and `.on_touch` (docs/touch-and-mouse.md), the platform behaviour table and
  `parallax::set_gesture_tuning` (docs/platform-feel.md), native views (docs/native-views-guide.md), and a credits
  page for every source Parallax ports (docs/credits.md). The README is now the app developer's front door.
- hello shows a short guide line under its box or emoji grid and on its trace pad; its and native-view's
  `parallax.toml` cover every target (native-view gains the app icon); native-view's README says what each target
  shows.
- `cargo parallax run web` hardened: request paths are percent-decoded and must be plain file names (no `..`, `:`,
  Windows drives or their encoded forms), request heads are bounded and time out, the port is bound before the build,
  app arguments are percent-encoded into the URL, and `--open` on Windows no longer goes through `cmd`.
- `parallax.toml`: a key named like a password, in any table, is refused without echoing its value; debug Gradle runs
  never see `PARALLAX_*_PASSWORD`, release runs skip Gradle's configuration cache, an empty key password is refused.
- `run ios --device` picks only a connected, paired device (Flutter's devicectl transport rule); a simulator name in
  two iOS runtimes asks for its udid. `build macos` refuses an `app.name` with `/`, `:` or a leading `.`.

## [0.1.10] - 2026-11-28 — NativeView gate: native views on every platform

Wave 15 (Phase: NativeView, issue #1), fork `parallax-gpui*` 0.3.14-parallax.12 (patches 0047–0072). The NativeView
gate passed on every target the machines can run (docs/native-view-gate.md): with only a native view updating, GPUI
draws 0 frames/s on Wayland (NVIDIA and Mesa), Windows, iOS, Android and the web.

### Breaking changes

- `gpui::HitboxBehavior` has a new variant, `BlockMouseExceptAncestors` (set by native views whose input reaches the
  window). Migration: a `match` on `HitboxBehavior` needs an arm for it; treat it like `BlockMouse` unless the code
  walks hitbox ancestors.
- Wayland native views: the app commits every buffer of its view's `wl_surface` through
  `gpui_linux::NativeViewBuffers`, never with a bare `wl_surface.commit` (that let a crop not fit its buffer, and the
  compositor ended the connection). Migration: take `let buffers = NativeViewBuffers::of(&view)` once (`None` off
  Wayland), then replace `surface.attach(..); surface.damage(..); surface.commit()` with
  `buffers.commit_buffer(&surface, &buffer, size)` from any thread; its `Committed` result says whether the buffer
  went up (`NotShown` while the view is hidden).
- Licences: `parallax-gpui-linux` is now `Apache-2.0 AND BSD-3-Clause` and ships `LICENSE-CHROMIUM`, and
  `parallax-gpui-windows` ships `LICENSE-CHROMIUM` too (code adapted from Chromium). Migration: apps that list their
  dependencies' licences add Chromium's BSD-3-Clause notice.
- The per-platform native-view examples named below became one example, `examples/native-view`
  (`--view webview2` on Windows). Migration: run `cargo run -p native-view` (docs/examples-native-view.md).

### Added

- Native views on Linux (Wayland): `NativeView::new` takes a `wl_surface` the app made on GPUI's connection and shows
  it as a subsurface under the window, in step with GPUI's frames, with no GPUI frame for the view's own
  (docs/native-view-wayland.md, fork patches 0047–0055). The wgpu renderer cuts native views' holes for every wgpu
  target. Example: `examples/native-view-wayland`.
- `NativeView::bounds` and `NativeViewInput`: where the window gets input over a view (Wayland, Windows, iOS), its
  element's listeners and its ancestors' hear it, and the view occludes elements painted behind it like a solid
  element (`HitboxBehavior::BlockMouseExceptAncestors`, fork patch 0049, docs/native-view.md).
- Windows: `NativeView` shows an app's composition swap chain (or any DirectComposition content) under GPUI's
  content, with no child window and no GPUI frame for the view's own presents; input over it reaches the view's
  element (patches 0056–0058, docs/native-view-windows.md, examples/native-view-windows). While a view shows, GPUI's frame
  goes through a DirectComposition surface, so a moving view and its hole change in the same composition frame,
  and leaves it over two frames, so no stale frame flashes when the last view hides. A window without views keeps
  upstream's swap chain exactly (premultiplied alpha). A view dropped while the window draws leaves at the next frame.
- Windows: a WebView2 page as a `NativeView`: `gpui_windows::composition_device` gives GPUI's DirectComposition
  device, and `NativeView::new` takes a visual made on it, such as a WebView2 composition controller's root visual
  target (patch 0071, docs/native-view-webview2.md, examples/native-view-webview2).
  `gpui_windows::on_composition_device_changed` tells the app when a lost GPU device replaced that device, so it
  makes its visual again; the example does, places the page with its window position (popups, IME), and follows a
  drag on the page until the release.
- iOS: `gpui::NativeView` shows an app's `UIView` under GPUI's content; touches over it reach the element's listeners
  (patches 0062–0064, [docs/native-view-apple.md](docs/native-view-apple.md)).
- macOS and iOS: a frame that moves, resizes, shows or hides a native view is presented in step with the view, so
  no gap shows for a frame; the Metal layer's alpha mode is logged (patch 0060).
- iOS native views turn with GPUI's content through a rotation, at the new size, with no stretch and no gap; where
  the screen resamples (a rotation's turn, Display Zoom) holes are cut a pixel inside their views, so no seam shows
  (patches 0060, 0061 and 0063).
- iOS: a native view can take the keyboard: while its focus handle is focused, GPUI's text input stays out of first
  responder, so the app can make its `UIView` (a `UITextField`, a `WKWebView`) first responder; focus back on a GPUI
  field takes it back (patch 0064, docs/native-view-ios.md#keyboard).
- `examples/native-view`: one native-view example for every target, with one log line format the check scripts
  share (docs/examples-native-view.md); it replaces the per-platform examples named in these entries (WebView2 is
  `--view webview2`; iOS: also a GPUI field next to a native `UITextField`).
- Web: `NativeView::new` takes a DOM element (`web_sys::HtmlElement`: an iframe, a video, a canvas) and shows it under
  GPUI's canvas, placed in GPUI's frame; the browser gives pointer input over an uncovered view to the element itself
  (trusted clicks, wheel scrolls, text selection), and GPUI's elements over it keep theirs (fork patches 0066–0069,
  docs/native-view-web.md, examples/native-view-web). `scripts/web-checks.mjs` gains a `native-view` suite.
- macOS: upstream's `native_view` and `native_view_appkit_field` examples build from the `parallax-gpui` fork crate
  (fork patch 0065). CI's `linux-touch` job runs the Wayland native view checks in a headless GNOME Shell
  (docs/native-view-wayland-checks.md).
- Wayland: a native view its element's clip cuts (scrolled partly out of a container) shows only its visible part,
  cropped from the app's buffer, as on the other platforms. The app commits every buffer through
  `gpui_linux::NativeViewBuffers::of(&view).commit_buffer(&surface, &buffer, size)`, from any thread: its commits and
  GPUI's take turns under one lock, so each carries a crop that fits its buffer (a resize's stale frames included)
  and the compositor never ends the connection (fork patches 0054 and 0055, docs/native-view-wayland.md#clipped-views). Views
  stack in paint order, a view shown again reuses its subsurface, and `NativeView::set_background` fills an opaque
  window's holes where a view hasn't drawn (GPUI's underlay subsurface).
  `scripts/wayland-native-view-checks.sh --mesa-compositor` runs the checks with the compositor on Mesa too.
- Android: `NativeView` shows an app's `SurfaceControl` (API 29+, under GPUI's buffer, placed with GPUI's frame) or
  any `View` (WebView, SurfaceView; laid out under GPUI's translucent surface), with no GPUI frame for the view's own;
  `parallax_android::with_activity` builds views, `forward_touches` sends gestures that start on a view to it too
  (React Native's `JSTouchDispatcher`, ported). Example: `examples/native-view-android` (docs/native-view-android.md).
- Android: `parallax_android::in_surface` is an opt-in `SurfaceControlViewHost` hosting (API 34+) that moves a View in
  step with GPUI's frame, for views without text input (docs/native-view-android-hosting.md);
  `TouchForwarding::Exclusive` gives a gesture to the View alone, and mouse wheel turns go to forwarded views.
- Checks that assert native views' content, not only the absence of a gap: `scripts/android-native-view-checks.sh`
  (emulator), `scripts/apple-native-view-checks.sh` with the per-frame counter `scripts/apple-native-view-frames.py`
  (iOS simulator, macOS recordings), and content, focus, page-content and offset-canvas rows in web-checks.mjs'
  native-view suite.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- Web: under scale emulation (DevTools' device mode, Playwright's `deviceScaleFactor`) GPUI sized its canvas for
  scale 1 and drew at the square of the scale (fork patch 0070).
- Web: where a browser's WebGPU canvases show nothing (Chromium 158 with its Vulkan feature on NVIDIA's Linux driver
  drew GPUI's window all black), GPUI detects it with a test clear read back at startup and draws with WebGL2,
  logging why (fork patch 0072, docs/web-webgpu.md).

- iOS: dropping the focused native view hands the keyboard back to GPUI, so a GPUI field focused next gets it; the
  native-view rotation and host-view code moved out of upstream's window.rs, and a restack-only frame presents in
  step (fork patches 0059-0064).
- Web native views leave the rest of the page's pointer events alone, follow a canvas that isn't at the page's
  origin, and give their layer, listeners and canvas styles back when the last view goes. GPUI's fields get keys
  back after focus was in an iframe or in a view that was dropped, and GPUI focusing a view no longer moves focus out
  of an `<input>` inside it. They are placed from the core's `native_view_placement` (fork patches 0066-0069).
- Web: when the WebGPU canvas probe reads blank and WebGL2 fails too, the window still opens on WebGPU, logging both
  failures (fork patch 0072).
- Android native views: Android focus follows GPUI's focused native view and Back reaches GPUI first (a tapped
  WebView no longer swallows it); views stack in GPUI's paint order and are clipped by GPUI's content mask
  (`SurfaceControl` crop on API 33+); on GL (API 30+) the renderer moves to Vulkan when a native view first shows, so
  holes are no longer black; a `NativeView` kept past its Activity no longer keeps the Activity alive.
- macOS and iOS: a frame that could not be presented (no drawable) no longer moves the native views; the next frame
  places them (fork patch 0060). macOS and iOS plan native view layouts with one shared copy in gpui_apple (fork
  patch 0059).
- Web: when the WebGPU canvas probe reads blank and WebGL2 fails, WebGL2 is tried once more after the next animation
  frame before the window stays on WebGPU (fork patch 0072).

### Changed

- The NativeView fork patches are split by concern and renumbered 0047–0072 (docs/patch-list.md); the patched GPUI
  they build is byte-identical to before the split.

## [0.1.9] - 2026-11-27 — Gate 4: text input and selection

Wave 14 (Phase 4: text input and selection), fork `parallax-gpui*` 0.3.14-parallax.11 (patches 0028–0046).

Breaking changes (details under Changed): `parallax_android::TouchSlopChanged` takes the reporting Activity's
window; `android_main!` takes a required `open_window` next to `launch`.

Migration: move the `cx.open_window(...)` call out of `launch` into `fn open_window(cx: &mut App)`, then write
`parallax::android_main!(launch, open_window)` and, on desktop, iOS and the web,
`parallax::run(|cx| { launch(cx); open_window(cx) })`.

### Added

- `parallax-ext::text_selection`: Flutter's text selection behaviour for Android and touch desktops as a pure state
  machine (taps, double and triple taps, long press, shift-tap, mouse drags, handle drags, toolbar anchors, the
  Material magnifier's position), with the per-platform rules as a new `text_selection` column of the behaviour
  table (`TextSelectionControls`; iOS is `Native`). hello's text field uses it and draws plain handles, a loupe and
  a Copy / Paste / Select all toolbar ([docs/text-selection.md](docs/text-selection.md)).
- iOS hardware keyboard: presses reach GPUI as `KeyDown`, `KeyUp` and `ModifiersChanged` (shortcuts, arrows,
  Escape, Tab); keys GPUI leaves unhandled still type into the focused field, once; Caps Lock state is reported
  (patch 0031, ported from Flutter's iOS key responder).
- iOS keyboard inset: `WindowInsets::ime` counts only the docked keyboard's part over the window (floating and
  undocked iPad keyboards, Split View, Slide Over, Stage Manager) and follows the keyboard's animation instead of
  jumping, frame-exact on the keyboard's own spring curve (patch 0032, ported from Flutter's keyboard inset
  manager and its React Native spring).
- iOS: `App::on_keyboard_layout_change` fires when the user switches keyboard layout or language (patch 0033).
- iOS text input: Flutter's `FlutterTextInputPluginTest.mm` cases run as a table against gpui_ios on the iOS simulator
  (`scripts/ios-text-oracle.sh`, patch 0028, [docs/ios-text-input.md](docs/ios-text-input.md)): all 47 rows pass.
- iOS native text selection (patch 0038): a focused GPUI field gets UIKit's own selection UI through
  `UITextInteraction`: caret, double tap for a word, highlight and draggable handles, the loupe, and UIKit's edit menu
  ([docs/ios-text-selection.md](docs/ios-text-selection.md)).
- iOS edit actions (patch 0036, from Flutter): Cut, Copy, Paste, Delete and Select All from the edit menu and the
  hardware shortcuts; paste only offers text, copy and cut are off in secure fields.
- iOS autofill (patch 0037): `TextInputConfiguration::autofill` becomes `textContentType` (Flutter's
  `ToUITextContentType`), so iOS offers passwords, one-time codes and contact details; no hint turns autofill off.
- Web app lifecycle (patch 0035): `App::on_app_lifecycle` now hears the page's focus, visibility, freeze and
  resume, the back/forward cache and unloading, as Chrome's Page Lifecycle states mapped to Flutter web's phases
  (docs/web-lifecycle.md).
- Web keyboard inset (patch 0035): `WindowInsets::ime.bottom` is the on-screen keyboard's height from the visual
  viewport, Flutter's rule, and `on_insets_changed` fires when it changes.
- OS reduce-motion and reduce-transparency settings on every target (patches 0039–0043, `parallax-android`):
  `App::reduce_motion` now starts as the OS setting and follows changes (iOS, macOS, Android's Remove animations,
  Windows' Animation effects, Linux's desktop portal, the web's `prefers-reduced-motion`), so GPUI's animations,
  animated SVGs and images stop moving when the user asks; new `App::reduce_transparency` /
  `set_reduce_transparency` likewise (iOS, macOS, Windows, Chromium), for translucent materials. An app's own
  `set_reduce_*` holds until the user changes that setting: an OS report in which it did not move keeps it, and
  Linux's late portal read never undoes one made in `launch` ([docs/os-settings.md](docs/os-settings.md)).
- Web IME placement (patch 0034): the hidden IME element follows the caret on desktop browsers, so CJK candidate
  windows open at the text; apps call `Window::invalidate_character_coordinates` when the caret moves. The element
  lets clicks through to the canvas (patch 0046).
- Web secure fields (patch 0034): while a `secure` field is focused the hidden IME element is an
  `<input type=password>`, so browsers and keyboards neither show nor learn what is typed; Enter in it submits on
  touch keyboards too. hello gains a password field.
- A finger drag moves the caret on Android (patch 0044): `Window::compete_for_touch_drag(kind)` lets an element win
  a touch drag once the touch passes the drag's slop, as Flutter's tap-and-drag recognizers do, so a text field keeps
  its taps and long presses. `TouchDragEvent` gains `start` (`TouchDragStart::Down` or `PastSlop(kind)`);
  `TextSelection::touch_drag_kind` gives the field's kind; hello's text field uses it ([docs/touch-drag.md](docs/touch-drag.md)).
- Touch pans in a scroll container that scrolls on one axis start only on that axis' travel, as Flutter's
  `VerticalDragGestureRecognizer` / `HorizontalDragGestureRecognizer` do (patch 0045; divs and `list()`), so a
  sideways drag in a vertical list (a field's caret drag, a desktop field's selection pan) is no longer taken as a
  scroll, and, as Flutter's tap and long press, a touch that strays past the touch slop is no tap or long press
  (a sideways swipe in a vertical list never clicks its row).
- `parallax-ext` is published, and the facade re-exports it as `parallax::parallax_ext`. Its text selection taps a
  caret's handle to toggle the toolbar (a handle drag and the magnifier start past the touch slop), treats obscured
  text as one word, offers the toolbar's buttons (`TextSelection::toolbar_buttons`: no Cut or Copy for a password),
  puts a range's end and the magnifier's line end upstream at a soft wrap (`TextLayout::caret_rect` takes an
  `Affinity`), starts a drag GPUI already won at once (`Input::DragWon`) and never places the caret for a cancelled
  touch (`Input::Cancel`). hello's toolbar gains Cut.

### Changed

- `parallax-android`'s licence is now `Apache-2.0 AND BSD-3-Clause AND MIT`: its reduce-motion reading is ported from
  React Native's `AccessibilityInfoModule.kt` (MIT), with `LICENSE-REACT-NATIVE`.
- `parallax-gpui-ios`'s licence is now `Apache-2.0 AND BSD-3-Clause AND MIT`: it ships React Native's keyboard
  spring (MIT) as Flutter does, with `LICENSE-REACT-NATIVE`.
- Android: one GPUI window per `ParallaxActivity` (was one per process, drawn only by the most recently started
  Activity). Two Activities in split screen both draw and take touch and text; each gets its window from the app's
  `open_window` (below). `onDestroy` closes the Activity's window, and an app closing its window finishes its
  Activity at once, even while it is paused or stopped (Flutter's `SystemNavigator.pop`). The app's lifecycle phase follows its most foreground Activity
  (`parallax-android`, docs/android-multi-window.md).
- Breaking: `parallax_android::TouchSlopChanged` takes the reporting Activity's window
  (`fn(&mut App, Option<AnyWindowHandle>, Pixels)`), and the facade retunes that window instead of every window
  (`parallax`). Apps using `parallax::android_main!` need no change for it.
- Breaking: `parallax::android_main!(launch, open_window)` and `parallax_android::android_main!(launch, open_window
  [, touch_slop_changed])` take the window opener as a required second argument (`parallax_android::on_load` too).
  `launch` sets the app up once per process; `open_window` opens one window and runs for every `ParallaxActivity`,
  the first one's right after `launch`, so a later Activity never silently re-runs `launch` (re-binding keys and
  globals). Migration: see the top of this section. hello's `launch` and `open_window` are shared by every target.

### Deprecated

- `parallax_android::Error::OneWindow`, no longer constructed; opening a window with no Activity waiting for one is
  the new `Error::NoActivityForWindow`.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- iOS: Select All in UIKit's edit menu selects the field's text; it left a caret at the end (patch 0036 tells the
  keyboard before an edit action moves the selection, not after).
- Android 9–10 (API 28–29): `WindowInsets::ime` now reports the on-screen keyboard (it stayed 0), and the
  keyboard no longer counts as bottom safe area: Flutter's `guessBottomKeyboardInset`, ported, and the generated
  manifest's `android:windowSoftInputMode="adjustResize"` (Flutter's app template), without which the keyboard never
  reached the view's insets (`parallax-android`, `cargo-parallax`).
- Android: Copy and Paste work: `read_from_clipboard` / `write_to_clipboard` reach `ClipboardManager` through
  Flutter's ported `PlatformPlugin` clipboard methods (plain text; `parallax-android`, docs/android-clipboard.md).
- Android: Gboard's select mode (text-editing panel, Select on) extends the selection: a key event's meta state now
  reaches GPUI's keystroke, since Flutter's responder synthesizes no Shift for a virtual keyboard
  (`parallax-android`; Gate 1's known limit 5).
- iOS: backspace deletes a Thai vowel, not its whole grapheme, and whole emoji; half an emoji from iOS no longer
  aborts or corrupts the text; `textInRange:` clamps; line granularity of the tokenizer follows the text's line
  breaks (Flutter's fixes, patch 0029).
- iOS: fields show the keyboard their `TextInputConfiguration::keyboard_type` asks for, and `secure` fields are
  secure text entry (patch 0030).
- iOS hardware keyboard (patch 0031): a key pressed across an IME composition is no longer swallowed (Option-e e e
  typed "é" and lost the second e), and a key's up goes to UIKit only when its down did.
- iOS hardware keyboard (patch 0031): holding Backspace, an arrow or a shortcut repeats it again (`KeyDown` with
  `is_held`, 500 ms then every 100 ms); it did one step since GPUI took the keys from UIKit.
- iOS native selection (patch 0038): removing the `UITextInteraction` no longer holds its slot borrowed while UIKit
  calls back into `hitTest:` (a borrow panic there would abort).
- iOS native selection (patch 0038): the selection UI also comes when UIKit itself makes the text input view first
  responder (`becomeFirstResponder` installs it), not only when GPUI focuses a field.
- iOS native selection (patch 0038): while a field edits, the text input view claims only touches on the field's
  text (the app's rects for the whole document) or a selection handle; an app whose `character_index_for_point`
  clamps no longer has every touch on the screen taken by UIKit.
- iOS native selection (patch 0038): one caret and one highlight. UIKit's caret and selection highlight no longer
  draw over the app's own (Flutter's clear `selectionHighlightColor`, and an empty cursor view for iOS 17+'s
  selection display); handles, loupe and edit menu stay UIKit's. Apps paint their caret and selection on iOS too.
- Web text input (patch 0034): `TextInputConfiguration::keyboard_type` now picks the software keyboard
  (`inputmode`), `autofill` sets `autocomplete` (else `off`), and the action key (`enterkeyhint`) is set only on iOS
  and Android, Flutter's rules; tested by rows from Flutter's text_editing_test.dart (docs/web-text-input.md).
- macOS direct touch (patches 0025, 0026), from the owner's Sidecar check: each finger keeps one id for its
  whole life (a finger landing or lifting while another moved was handled twice: started, cancelled and started
  again, or moved twice); a touch the system cancels is cancelled where it last was, not at (0, -32). `hello` logs
  `trackpad pinch end`.

## [0.1.8] - 2026-11-27 — Gate 3: desktop touch

Wave 13: desktop touch on Windows, Wayland, X11 and macOS 27 (patches 0021–0027, fork `parallax-gpui*`
0.3.14-parallax.10), pen on Windows, the iOS touch id fix, the Windows and Linux injection harnesses and Gate 3's
desktop trace replay. Gate 3 is synthetic-verified (injected touches; no touchscreen yet); macOS waits on a live
Sidecar check.

Breaking changes (details under Changed): touchscreens and pens on Windows, Linux and macOS 27 now reach apps as
`TouchEvent`s through GPUI's recognizers instead of the OS's emulated mouse events (a tap still clicks, once; a long
press no longer right-clicks); macOS's `min_touch_target` is 36 (was 44); `parallax-gpui-windows`,
`parallax-gpui-apple` and `parallax-gpui-macos` change licence to `Apache-2.0 AND BSD-3-Clause`.

### Added

- Desktop touch in the behaviour table: the macOS, Windows and Linux rows give a touch or pen Flutter's touch slops
  (18 / 36 / 18; the desktop embedders send none) and a mouse the precise-pointer ones, checked by
  `desktop_pointer_slops_table`; documented with Flutter's drag devices and desktop tap-target rules
  (docs/desktop-touch-behaviour.md).
- Gate 3 replay: `trace_replay` reads the `windows`, `wayland` and `x11` trace folders and compares them with the
  phone and browser traces under every row; the fixture contract for desktop harnesses is docs/traces-desktop.md.
- Windows touch and pen (patch 0021, fork `parallax-gpui*` 0.3.14-parallax.10): touchscreen and pen input on Windows
  reaches GPUI as `TouchEvent`s (`device` Touch or Pen, pen pressure as `force`, the pointer's own time stamp), so
  taps, pans, flings, long presses and pinches work as on a phone. Windows' `WM_POINTER` handling is ported from
  winit v0.30.13. Cancelled pointers and lost captures cancel the touch, and a hovering pen moves the mouse. The
  mouse messages Windows makes from touch and pen are dropped (Flutter's `MI_WP_SIGNATURE` check), so a tap clicks
  once, through GPUI's recognizer. Mouse and touchpad input are unchanged
  ([docs/desktop-touch-windows.md](docs/desktop-touch-windows.md)). Each `WM_POINTER` message reads its own pointer's
  samples, as Flutter's embedder does, not winit's whole frame: skipping a frame's other messages stopped Windows
  sending a pinch's later frames. Each sample carries its own pressure; a pointer whose up never arrived is
  cancelled before its next down; a hovering pen leaving the window ends the mouse hover; and a touch's end that
  comes while GPUI is busy waits for it, so no touch stays open.
- Windows touch checked with real input (Gate 3): CI's `windows-touch` job injects touch, pen and mouse into hello
  through a synthetic pointer device (dev-only `touch-inject`), records the Windows gesture traces the replay
  compares with Android, web and iOS, and runs runtime checks of patch 0021 (taps, drags, pinch, cancel, pen, pen
  hover, title bar, mouse, 150 % scale); hello's trace pad also logs pen force and mouse input
  ([docs/windows-touch-harness.md](docs/windows-touch-harness.md)).
- Wayland touch (patch 0022, fork `parallax-gpui*` 0.3.14-parallax.10): touchscreens on Wayland reach GPUI as
  `TouchEvent`s (taps, pans, flings and pinches through GPUI's recognizer, as on mobile), with the compositor's event
  time as `time_stamp`. Ported from winit's Wayland touch handling ([docs/desktop-touch-linux.md](docs/desktop-touch-linux.md)).
- X11 touchscreens (patch 0023, ported from winit 0.30.13): gpui_linux's X11 windows select XInput 2 touch
  events (XInput 2.2 and later) and send them as `TouchEvent`s (`device: Touch`, the server's event time as
  `time_stamp`), so taps, pans, pinches and overscroll work on X11 as on phones. The pointer events the X server
  emulates from a touch are dropped, so a tap clicks once ([docs/desktop-touch-linux.md](docs/desktop-touch-linux.md#x11)).
- Linux touch checked live: `scripts/record-traces.sh wayland` and `x11` record the Gate 2 gestures from hello in
  Weston's headless backend (real `wl_touch` from Weston's test plugin; X11 through Xwayland's XInput 2 touch), at
  output scale 1 and 2. They replay to the same taps, long press, pans, flings and pinch as Android, the web and
  iOS, a tap clicks once, and every touch keeps its own id in logical px. CI runs it (`linux-touch`)
  ([docs/traces-desktop.md](docs/traces-desktop.md#linux-weston-headless)).
- Direct touch on macOS 27 (patches 0024–0026): touchscreen Macs and iPads used as Sidecar displays send GPUI
  `TouchEvent`s (ids, phases including `Cancelled`, device `Touch`, the event's own time stamp) through a gesture
  recognizer on GPUI's view, so taps, pans, flings, long presses and pinches go through GPUI's touch recognizers. No
  change before macOS 27. Add `NSIsTouchNative` (true) to your app bundle's Info.plist to turn off AppKit's
  mouse/scroll emulation of touches; without it the mouse, scroll and magnify copies AppKit marks as touch's are
  dropped while touches are down, and a `mouseCancelled:` ends the press ([docs/desktop-touch-macos.md](docs/desktop-touch-macos.md)).
  Not yet checked on touch hardware.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- iOS touches keep their own `TouchId` (patch 0027): gpui_ios took the id from the `UITouch` address, which UIKit
  reuses, so a double tap's second touch had the first's id. Ids now count per touch, as Flutter's pointer
  identifiers do.
- Wayland and X11 windows blocked by a modal child still get a touch's end or cancel, so no touch stays open.

### Changed

- Desktop touchscreens and pens (Windows, Wayland, X11, macOS 27) send `TouchEvent`s, and the mouse events the OS
  emulates from them are dropped: touch → mouse now comes from GPUI's own recognizer (on by default, opt out per
  element with `.on_touch`), as on phones, so a tap clicks once and the OS's press-and-hold right click is gone.
  Mouse, trackpad and touchpad input are unchanged.
- Trace lines take an optional sixth field, the device (`Touch` or `Pen`); lines without it read as `Touch`. hello's
  trace pad logs it.
- hello's desktop window is 400 × 700 logical px (was 400 × 400), so the recorded gestures fit on desktop.
- `parallax-gpui-windows`, `parallax-gpui-apple` and `parallax-gpui-macos` are `Apache-2.0 AND BSD-3-Clause` and
  ship `LICENSE-FLUTTER` (patches 0021 and 0024 port from Flutter's Windows and Apple embedders). `parallax-gpui-windows` and
  `parallax-gpui-linux` credit winit in their READMEs (patches 0021–0023 port from it; the licence stays Apache-2.0).
- macOS's behaviour row asks for a 36 pt touch target (`APPLE_MACOS_MIN_TOUCH_TARGET`, Apple's macOS 27 touch
  guidance; was Cupertino's 44: Flutter has no macOS touch value).
- CI's `linux-touch` and `windows-touch` jobs run on pull requests, `main` and manual runs, like `android-smoke`.

## [0.1.7] - 2026-11-27 — Gate 2: pinch, overscroll, haptics

Wave 12: Phase 2's gestures wired into GPUI (patches 0016–0020, fork `parallax-gpui*` 0.3.14-parallax.9), Android's
device touch slop, touch time stamps and Gate 2's trace replay.

Breaking changes (details under Changed): `TouchEvent::time_stamp`, `PinchEvent` built with `PinchEvent::new`, two
new `GestureTuning` fields, `Behaviour::gesture_tuning(reported)` and `TouchSlop`, and `parallax_android::on_load`'s
touch slop hook.

### Added

- Touch pinch (patch 0016): two or more fingers on an element with an id and `on_pinch` pinch it, through
  upstream's `PinchEvent`, which gains `touch: Option<TouchPinch>` (`Start` / `Update` / `End` with Flutter's scale
  details: focal and local focal point, scale, horizontal and vertical scale, rotation, pointer count, focal point
  delta, end velocity and scale velocity). A touch pinch fills `position` and `delta` like a trackpad pinch, so one
  listener zooms for both. The deepest `on_pinch` element under the fingers gets it; who wins the fingers follows
  Flutter's gesture arena: one finger still taps and pans, a running pan never becomes a pinch (a joining finger is
  the pan's), fingers dragged together pan, and a claimed long press beats the pinch. `Window::join_pinch` and
  `PinchEvent::touch_owner()` let custom elements take part ([docs/pinch.md](docs/pinch.md)).
- Overscroll in scroll containers (patch 0017): a touch or trackpad pan dragged or flung past a `div` scroll
  container's edge bounces (iOS, macOS: Flutter's friction and spring), stretches (Android: Material 3's stretch,
  recedes on release) or stops hard (Windows, Linux), per the behaviour table; `Glow` (Material 2) on request.
  Trackpad pans drag and fling like a finger (Flutter's `PointerPanZoom`), with the platform's own momentum skipped;
  mouse wheels stop a fling and stay clamped, as in Flutter. A container follows Flutter's scroll activities: a
  touch on a moving container holds it and taps nothing, an offset set from outside stops a fling there, new extents
  restart it, and a horizontal container with nothing to scroll takes no drag. `gpui::overscroll::Overscroll`, `GestureTuning::overscroll` (default `None`: GPUI
  unchanged) and a per-container `.overscroll(..)`; `Overscroll::None` opts a container out
  ([docs/overscroll.md](docs/overscroll.md)). `uniform_list` and `list` don't overscroll yet.
- Haptics (patch 0018, [docs/haptics.md](docs/haptics.md)): `gpui::Haptic` (Flutter's eight `HapticFeedback` calls),
  `Window::perform_haptic(kind)` and `PlatformWindow::perform_haptic` (no-op by default, as on desktops), and
  `GestureTuning::long_press_haptic`, which the window plays once when an element claims a long press. The behaviour
  table's `haptics.long_press` fills it (Android vibrate, iOS heavy impact), so a long press that shows a tooltip, or
  any element that claims one, plays the platform's haptic with no app code. Android plays every kind with Flutter's
  ported `PlatformPlugin.vibrateHapticFeedback` (`View.performHapticFeedback`); iOS (gpui_ios) with
  `UIImpactFeedbackGenerator`, `UISelectionFeedbackGenerator`, `UINotificationFeedbackGenerator` and the vibrate
  system sound, as Flutter's `FlutterPlatformPlugin.mm`; the web (gpui_web) with `navigator.vibrate` and Flutter
  web's durations, where the browser has it.
- `Window::set_gesture_tuning` and `Window::gesture_tuning` (patch 0019): read and retune an open window's tuning in
  place (touches in progress keep their state); `PlatformWindow::set_gesture_tuning` (no-op by default) passes it
  to the backend, so gpui_web's keyboard tap shadow clears at the new touch slop.
- `gpui::play_trace` and `gpui::TraceStep` (patch 0013, `test-support`): one player for recorded input traces on the
  test platform's clock, with optional frames; the fork's gesture, pinch and overscroll tables and Parallax's
  `trace_replay` all use it.
- Android reads its device touch slop at runtime: `ParallaxSurfaceView` sends `ViewConfiguration.getScaledTouchSlop()`
  with every density (as Flutter's FlutterView sends `physicalTouchSlop`), and `parallax_android::touch_slop()` gives
  it in logical pixels. The behaviour table's Android row uses it, with 8 dp as the fallback, and the facade's
  `android_main!` applies it again, on the next looper turn, to the app's tuning and each open window's own when a
  density change moves it, while the platform owns the tuning.
- `parallax::set_gesture_tuning(cx, tuning)`: the app's own gesture tuning, recorded as the app's
  (`parallax_platform::behaviour::TuningSource`), so a density change never overrides it, even when it equals the
  platform's. Use it in place of `cx.set_gesture_tuning`.
- Touch time stamps (patch 0020, [docs/touch-time-stamps.md](docs/touch-time-stamps.md)): `TouchEvent::time_stamp`,
  when the platform says the touch happened (Flutter's `PointerEvent.timeStamp`), on GPUI's executor clock. Android
  fills it from `MotionEvent.getEventTime()`, iOS (gpui_ios) from `UITouch.timestamp`, the web (gpui_web) from
  `PointerEvent.timeStamp`. Velocity tracking (flings, pinch velocity) samples at the time stamp, so touches a
  platform delivers late or in bunches fling as fast as the finger moved; `None` is timed at dispatch, as before.
- Trace replay for Gate 2 ([docs/traces.md](docs/traces.md)): hello's trace pad ("Record touches") logs every touch
  in the trace format, timed by its time stamp; `scripts/record-traces.sh` records it on the web (headless Chromium
  over CDP, `scripts/cdp-touch.mjs`), the iOS simulator (idb on the owner's Mac) and the Android emulator (multi-touch events on its touchscreen); the
  `trace_replay` test replays every trace under every behaviour row and checks the platforms agree.
  `scripts/locate-colour.py` finds a colour on a screenshot (PNG too) for it and `android-smoke.sh`, and
  `scripts/hello-android.sh` is the one hello launch both scripts share.
- hello: the box zooms with a two-finger or trackpad pinch and shows the zoom and rotation, shows its colour as a
  tooltip on hover or long press (the long press plays the haptic); the emoji grid scrolls and shows the platform's
  overscroll.

### Changed

- **Breaking:** `TouchEvent` has a new public field, `time_stamp` (struct literals need `time_stamp: None`), and
  `PinchEvent` a public `touch` (`None` for trackpad pinches) and a private owner: build it with
  `PinchEvent::new(position, delta, modifiers, phase)` in place of a struct literal. `GestureTuning` has two,
  `overscroll` and `long_press_haptic`: literals without `..GestureTuning::default()` need them.
- **Breaking** (`parallax-platform`): `Behaviour::gesture_tuning` takes the reported touch slop
  (`gesture_tuning(None)` keeps the table's values) and now fills `overscroll` and `long_press_haptic` from the row;
  `Behaviour::touch_slop` is a `TouchSlop` (`Unset`, or `Device { fallback }`) in place of `Option<Pixels>`.
  `behaviour::Overscroll` is GPUI's `gpui::overscroll::Overscroll` (same variants) and
  `behaviour::Haptic` is `gpui::Haptic` (eight kinds, not three), both re-exported; new
  `Behaviour::retune(source, current, reported)` with `TuningSource`.
- **Breaking** (`parallax-android`): `on_load` takes a `TouchSlopChanged` hook (`fn(&mut App, Pixels)`, run on its
  own looper turn), and `android_main!` takes one as an optional second argument. Java pulls text-input calls and
  haptics in one `nativeFrameworkCalls` per frame; haptics are dropped while the Activity is paused.
- An element with `on_pinch` and an id now decides its touches like one with `on_click`: an ancestor's `on_touch`
  no longer takes them.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- Flings from the web no longer fall short: GPUI timed touches when it received them, and least squares read the
  browser's jittered frame-rate delivery as a slowing finger (the recorded web fling replayed ~40 % shorter than
  iOS's; with time stamps the two agree within the replay's tolerance under every behaviour row).
- Android: a density change (`wm density`, display size setting) now reaches GPUI's scale. The surface keeps its pixel
  size, so no `surfaceChanged` came; the density now also comes with the insets report the configuration change
  triggers.
- macOS: a trackpad scroll cancelled before it moved (`NSEventPhaseCancelled`) is `TouchPhase::Cancelled`, not
  `Moved`, so the pan it started ends.
- `scripts/sync-fork.sh` takes a hand-written Zed version of a patch's manifest hunk (`patches/zed/*.manifest.patch`,
  `patch-paths.sh --drop-manifests`), so 0018 rebuilds on our Zed fork.
- `scripts/android-smoke.sh`: closes another app's ANR or crash dialog that is already up before each step
  (`hide_error_dialogs` only stops new ones), and retries a rotation the emulator ignored, failing with a clear
  message after the retry.

## [0.1.6] - 2026-11-26 — Phase 2 gestures and physics

Wave 11: Phase 2's gestures and physics, ported from Flutter 3.50.1 into our GPUI fork (patches 0011–0015, fork
`parallax-gpui*` 0.3.14-parallax.8) with Flutter's tests as the oracle.

### Added

- Flutter's velocity trackers (patch 0011): `VelocityTrackerKind` (`LeastSquares`, `IOSScrollViewFling`,
  `MacOSScrollViewFling`) and `GestureTuning::velocity_tracker`; a fling starts from the estimate each platform's
  native scroll views use.
- Flutter's physics (patch 0012): `gpui::physics` (`Tolerance`, `Simulation`, `FrictionSimulation`,
  `SpringSimulation`, `ScrollSpringSimulation`, `near_equal`, `near_zero`, `precisionErrorTolerance`), with springs on
  GPUI's own `SpringConfig` (new `SpringConfig::with_damping_ratio`); `BouncingScrollSimulation`,
  `ClampingScrollSimulation`, `ScrollMetrics`, `ScrollDecelerationRate` and `tolerance_for` at the crate root.
- `gpui::constants`: Flutter's `constants.dart` under its own names (`kTouchSlop`, `kDoubleTapTimeout`, ...), and
  `gpui::slops(kind, touch_slop)` / `gpui::Slops`: Flutter's hit, pan and scale slops per pointer kind.
- `App::set_gesture_tuning` / `App::gesture_tuning` (patch 0014): the app's tuning for windows opened afterwards;
  `GestureTuning::max_fling_velocity`, the fling ceiling (macOS's is 64000 px/s).
- `parallax-platform`: the target → behaviour table (`behaviour::TABLE`, `current_behaviour()`, `web_behaviour`):
  Flutter's `TargetPlatform` defaults for touch slop, scroll physics, velocity tracker, overscroll, haptics and touch
  target ([docs/behaviour.md](docs/behaviour.md)).
- `parallax::run(launch)`: the desktop, iOS and web entry point. It and the facade's `android_main!` apply the
  current target's behaviour row before `launch`, so every app gets its platform's feel and may override it in
  `launch`. `parallax::set_platform_gesture_tuning` returns `Result<(), parallax_platform::Error>`.
- Flutter's scale (pinch/rotate) recognizer (`gpui::scale`) and overscroll indicator state (`gpui::overscroll`: glow,
  stretch, `AxisDirection`), patch 0015. Ported and tested, **not wired** into touch dispatch or scroll containers
  yet (Wave 12).

### Changed

- **Breaking:** `ScrollPhysics` is Flutter's: `Bouncing { deceleration_rate: ScrollDecelerationRate }` and
  `Clamping` replace `Exponential { decay_per_ms }` and `FrictionSpline { friction, pixels_per_inch }`
  (`ScrollPhysics::ios()` and `::android()` remain, now `const fn`). It carries Flutter's fling limits, spring and
  overscroll maths (`create_ballistic_simulation`, `apply_physics_to_user_offset`, `apply_boundary_conditions`).
  **Breaking:** `GestureTuning` has a new field, `max_fling_velocity`.

Behaviour apps will feel:

- Touch slop is Flutter's `kTouchSlop`, 18 px (was 8): a touch may wander further and still tap. Android uses its
  `ViewConfiguration` default of 8 dp; the web keeps 18 on every host, Android included, as Flutter web does.
- Double tap is Flutter's: the second tap must start within 300 ms of the first's release (was 400 ms, timed up to
  up), within 100 px of where the first started (was 16 px), at least 40 ms after the first started
  (`GestureTuning::multi_tap_min_interval`, new), and on the same target: a tap on another button nearby starts a new
  count instead of double-clicking it.
- A release flings only if it is fast enough and moved more than 18 px over the samples its velocity came from
  (Flutter's `isFlingGesture`): a slow, short drag no longer flings.
- Android flings run Flutter's `ClampingScrollSimulation`: they start at the release velocity and stop smoothly
  instead of with a jump (AOSP's spline fails Flutter's tests). iOS flings run `BouncingScrollSimulation`'s friction;
  macOS flings decelerate faster (Flutter's `fast` rate) and may start up to 64000 px/s.
- iOS and macOS rows, and `GestureTuning::default()`, need a 100 px/s release to fling (Flutter's
  `BouncingScrollPhysics`); the others 50 px/s.
- The touch recognizer reads the executor's clock (`background_executor().now()`), so GPUI's test platform can drive
  tap, long-press and fling timing.
- **Licence:** `parallax-gpui` is now `Apache-2.0 AND BSD-3-Clause` and ships Flutter's licence as `LICENSE-FLUTTER`;
  `parallax-platform` likewise (its behaviour table ports Flutter's defaults).

## [0.1.5] - 2026-11-26 — macOS text hotfix

Every macOS app built on Parallax 0.1.1 to 0.1.4 drew no text. Upgrading to 0.1.5 fixes it with no app changes.
Still built on the GPUI fork `parallax-gpui*` 0.3.14-parallax.7 (no patch changes).

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- macOS draws text: `parallax-platform` now turns on `gpui_platform`'s `font-kit` feature. 0.1.1 to 0.1.4 built
  without it, so `gpui_macos` used GPUI's `NoopTextSystem` and every macOS app drew no text (boxes only).
- The `hello` example's desktop binary logs to stderr (`env_logger`, `warn,hello=info` by default, `RUST_LOG` to
  change the level).

## [0.1.4] - 2026-11-26 — Gate 1

Wave 10: **Gate 1 passes**: Android text input, mouse, autofill and locales, checked with Gboard on API 28, 33 and 35
emulators ([docs/gate-1.md](https://github.com/xuckless/parallax/blob/v0.8.0/docs/gate-1.md); no real-device testing yet). Built on `gpui-pre` 0.3.14 plus Parallax's
patches, published as the GPUI fork `parallax-gpui*` 0.3.14-parallax.7. Checked by unit, JVM and patch tests and an
API 35 emulator smoke test in CI.

### Added

- `BackGestureEvent::source` (`BackGestureSource::EdgeSwipe` or `Key`): Android's Back key and navigation-bar button
  are `Key`, with no pointer behind them. **Breaking:** every `BackGestureEvent` literal names its source; neither
  type has a `Default` any more, so a literal can't pick one silently.
- `TextSystem::invalidate_fonts`: drops cached font ids and line layouts without adding fonts, for a platform text
  system whose font matching changed (Android's locale order uses it).
- `PlatformWindow::end_composition` (patch 0010, no-op by default): GPUI calls it after ending a field's composition
  on focus loss, so a platform's native IME ends its side too (macOS `discardMarkedText`, the web IME mirror's blur
  and refocus).
- `Window::leave_touch_to_gestures` is public: a custom element that handles taps or scrolls itself keeps an ancestor's
  `on_touch` from taking the touch, as a div with `on_click` or `on_scroll` already does.
- `parallax-android`: a mouse or trackpad is a real mouse: clicks with click count, right and middle click, hover
  moves, wheel and two-finger trackpad scrolling (no longer synthesized taps).
- `parallax-android`: autofill. `TextInputConfiguration`'s autofill hint reaches Android's autofill service, which can
  offer and fill the focused field.
- `parallax-android`: runtime locale changes. Changing the app's or system language reorders the font fallback (for
  example Chinese vs Japanese glyphs for the same Han characters) without a restart.
- CI runs an Android emulator smoke test (API 35): `examples/hello` launches, takes taps and typing, rotates,
  backgrounds and resumes, waiting for the first frame on each new surface.

### Changed

- `parallax-android`: emulators try GL before Vulkan (the API 33 emulator's Vulkan drew black, then garbled glyphs);
  devices still try Vulkan first.
- A gesture recognized from touches (tap, pan, long press) reports the device of its own touch in
  `Window::pointer_source()`, not of the latest touch, so a pen and a finger down together no longer mislabel each
  other. A fling's momentum keeps the device that flung it, its closing scroll included when another touch catches
  it.

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- `parallax-android`: mouse buttons pressed or released out of order (right up before left, say) send a `MouseDown`
  or `MouseUp` for the button that changed, not the wrong one.
- `parallax-android`: autofill's anchor rect follows the field when it scrolls or resizes under the keyboard.
- `parallax-android`: an email, URL or search field keeps its keyboard layout when suggestions are off (GPUI's
  default); a secure one is a plain password field.
- `parallax-android`: after a rotation on API 28 the app redraws at the new size (it kept the old frame until the
  next input); a resize now makes a new surface.
- `parallax-android`: colours are no longer dimmed: Android's default focus highlight greyed the whole view.
- `parallax-android`: surface lifecycle: a failed surface attach retries through device recovery instead of leaving a
  blank window, each start or recovery builds one surface, and the first frame is logged on every new surface.
- `examples/hello` on the web: it panicked at the first draw (a browser gives GPUI no system fonts); it now embeds
  Noto Sans and Noto Sans Arabic. An app on the web must load its own fonts with `TextSystem::add_fonts`.
- A field's composition (an underlined IME range) ends when focus leaves it (patch 0010), so the next IME session
  doesn't get a stale range back and replace typed text. The native IME is told too, on macOS and the web, so moving
  focus from code mid-composition no longer types the composed text a second time.

### Known limits

- Android mouse: no hover enter/exit (`is_hovered` stays false), no pointer icons. Android autofill sees one field at
  a time and never offers to save (GPUI has no API to end an autofill context).
- Gboard's select mode (Shift + arrows) moves the caret instead of extending the selection.
- macOS: patch 0010's `discardMarkedText` is not yet checked with a real input method (web is checked in headless
  Chromium).
- Emulators on GL get a 16-bit (RGB565) surface, so dark colours are slightly quantized there; devices are not
  affected.
- API 28: the first show of many new emoji at once stalls a few frames (100 new emoji ≈ 92 ms, once).
- `examples/hello` on the web embeds no CJK font, so its CJK text shows missing glyphs.

## [0.1.3] - 2026-11-26

Wave 9: our GPUI fork, core patches and Android text input. Built on `gpui-pre` 0.3.14 plus Parallax's patches.
Verified on the Android emulator (no real-device testing yet).

### Added

- Our patched GPUI fork, published as `parallax-gpui*` crates (one per `gpui-pre-*` crate); every Parallax crate
  depends on it, so apps get each patch from crates.io.
- Pointer device on every pointer event: `TouchEvent::device` (mouse, touch, pen) and `Window::pointer_source()`,
  which says the device and whether the event was synthesized from touch. Taps reach `on_click` as
  `ClickEvent::Touch`.
- `.on_touch` on `StatefulInteractiveElement`: raw touches without touch → mouse emulation; the deepest handler under
  the touch wins, and buttons or scroll containers inside still click and scroll.
- `TextInputConfiguration`: `keyboard_type`, `secure` and an autofill hint (Android sends keyboard type and secure;
  autofill is not sent yet).
- `parallax-android`: soft-keyboard text input through Flutter's ported `InputConnectionAdaptor` and `TextInputPlugin`
  (checked with Gboard on the API 35 emulator, including autocorrect and suggestion picks).
- `parallax-android`: colour emoji drawn by Android itself, so every Android version draws its own (COLRv1 included).

### Fixed

- `parallax-push-notifications` on Windows delivers a push sent while the app is closed: the MSIX names a COM server that
  Windows starts the app with (`[windows] wns_app_id`, `wns_remote_id`), `started_by_push()` says to open no window, and the
  WNS channel renews itself before its 30 days end ([services-phone.md](docs/services-phone.md)).
- The back button can be claimed again right after typing (it was ignored until the next touch or mouse move).

### Known limits

- Android mouse and trackpad clicks arrive as synthesized taps; no hover or wheel yet. No Android autofill yet.

## [0.1.2] - 2026-11-26

Wave 8: Android keys, fonts and lifecycle. Built on `gpui-pre` 0.3.14. Verified on the Android emulator (API 28 and 35
images; no real-device testing yet).

### Added

- `parallax-android`: hardware keys through Flutter's ported `KeyboardManager` and `KeyEmbedderResponder` (KeyDown,
  KeyUp, modifiers, caps lock), Android key codes → GPUI keys as one table, the back button as upstream's back gesture
  (cancelled presses cancel).
- `parallax-android`: Android system fonts from `fonts.xml`, with per-language fallback (regional Chinese, Japanese and
  Korean glyphs) and colour emoji where the system ships the CBDT emoji font.
- `parallax-android`: Activity lifecycle mapped to GPUI's lifecycle, active, visibility and memory-warning hooks; the
  window follows the most recently started Activity; GPU device-loss recovery with backoff through the backend table.
- `cargo-parallax`: `[app] icon` renders an SVG to Android launcher icons (densities + adaptive icon); generated
  Activities use `singleTop`.
- JVM tests for the ported Java (Robolectric), starting with Flutter's `AndroidTouchProcessorTest`.

### Known limits

- Emoji are blank on Android images that ship only the COLRv1 emoji font (Android 15 emulator); Android-drawn emoji
  are planned for 0.1.3.
- No text input yet (keys don't insert text). One GPUI window per process: in split-screen only the most recently
  started Activity draws. Locale changes after start aren't followed yet.

## [0.1.1] - 2026-11-25

The Phase 1 skeleton: one GPUI app on desktop, web and Android. Built on `gpui-pre` 0.3.14 (unpatched).
Verified on the Android emulator (no real-device testing yet).

### Added

- `parallax-android`: GPUI on the Android main Looper (`ALooper_addFd` + eventfd dispatcher, worker pool, timer
  thread); `gpui_wgpu` on Vulkan with a GL fallback, from one backend table; surface lifecycle as one state machine
  (none, ready, lost) with surface and device-loss recovery; system bar, cutout and IME insets; touch through
  Flutter's ported `AndroidTouchProcessor` and `MotionEventTracker` into upstream `TouchEvent`s; `android_main!`.
- `parallax-platform`: one target → platform table (desktop, web and iOS upstream; Android → `parallax-android`).
- `parallax`: facade re-exporting `gpui`, `parallax-platform` and `parallax-android`.
- `cargo-parallax`: `cargo parallax run android` builds the app, generates a Gradle project from `parallax.toml`,
  installs and launches the APK.
- `hello` example (in the repository): a box that changes colour on tap, on desktop, web and Android.

### Known limits

- 53 Android platform methods are stubs (lifecycle, keys, clipboard, appearance, system services); see
  [docs/android-stubs.md](docs/android-stubs.md).
- No text input or hardware keys on Android yet; no system fonts there yet.
- The desktop tap → click in `hello` is checked by hand, not by a script.
- `cargo parallax run android --release` still builds a debug-signed APK.
- iOS builds in CI only; not run.

[0.3.0]: https://github.com/xuckless/parallax/releases/tag/v0.3.0
[0.2.0]: https://github.com/xuckless/parallax/releases/tag/v0.2.0
[0.1.1]: https://github.com/xuckless/parallax/releases/tag/v0.1.1
