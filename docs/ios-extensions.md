# iPhone extensions

An iPhone extension is a second program in the app's bundle that iOS starts on its own: a widget extension draws Live
Activities and home-screen widgets, a notification service changes a push before it shows, a share extension takes
what another app shares. A plugin declares one, built from Swift in the plugin's crate; `cargo parallax` writes it as
a target of the generated Runner project, embedded in the app's `PlugIns` ([ios_extensions.rs](../crates/cli/src/ios_extensions.rs)).

```toml
[package.metadata.parallax.ios.extensions.ParallaxSurfaces]
kind = "widget"
sources = ["apple/extension", "apple/shared"]
entitlements = { "com.apple.security.application-groups" = ["group.$(PRODUCT_BUNDLE_IDENTIFIER)"] }
```

- The table's name is the target's name and the last part of the bundle id: `<app id>.ParallaxSurfaces`. Letters,
  digits and `-` only; two crates declaring the same name stop the build (`PluginExtensionClash`).
- `kind` is a row of `KINDS`, ported from apple-targets: `widget`, `notification-service`, `notification-content`,
  `share`. It sets `NSExtensionPointIdentifier` and, for kinds iOS starts through a class, the principal class
  (`NotificationService`, `NotificationViewController`, `ShareViewController` in the extension's module). A new kind
  is a new row.
- `sources`: directories whose `.swift` files are compiled into the extension, by Xcode, not by the plugin build.
  Code both sides need (ActivityKit attributes, an App Intent) is listed in the plugin's `sources` too.
- `attributes` become `NSExtensionAttributes` (a share extension's activation rule); `info_plist` adds other keys.
- `extension_widgets = { <extension> = ["Widget()"] }` (in the `ios` table): another plugin's widgets, added to that
  extension's `widget_bundle`, so a plugin's widget is there only in apps that depend on it (parallax-live-activities
  adds `ParallaxLiveActivity()` to `ParallaxSurfaces`).
- `widget_bundle = { widgets = ["MyWidget()"], app_widget = "ParallaxHomeScreenWidget" }` (a widget
  extension): cargo parallax writes its `@main` WidgetBundle, `<name>Bundle.swift`, listing `widgets`, then one
  generated `Widget` per `[[widgets]]` kind of the app's parallax.toml whose body is `app_widget(kind:title:description:
  families:).body`. With kinds, it also gets the App Group `group.$(PARALLAX_APP_ID)` and `ParallaxAppGroup` in its
  Info.plist ([home_screen_widgets.rs](../crates/cli/src/home_screen_widgets.rs)).
- `entitlements` are the extension's own, written to `Extensions/<name>/<name>.entitlements`. An App Group shared with
  the app must be in both.
- The extension's Info.plist (`Extensions/<name>/Info.plist`) is generated every run, with the app's display name and
  versions. Its build settings follow apple-targets: Swift 5, iPhone and iPad, `APPLICATION_EXTENSION_API_ONLY`,
  `SKIP_INSTALL`, the app's `min_ios`, and Debug.xcconfig or Release.xcconfig underneath, so the app's team signs it.
- The extension is Swift only: it links no Rust. It reads what the app writes into a shared App Group.

Parallax's own first extension is [parallax-os-surfaces](../plugins/os-surfaces/README.md)' renderer, which draws
the surfaces of Live Activities and home-screen widgets, described in Rust.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
