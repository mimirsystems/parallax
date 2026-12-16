# Plugins' Swift and Objective-C

How `cargo parallax` builds the `sources` of `[package.metadata.parallax.apple]`, `.ios` and `.macos`
([plugins.md](plugins.md) has the keys): `link_apple` in [plugin.rs](../crates/cli/src/plugin.rs), before the app's
cargo build, once per architecture, for iOS ([cli-ios.md](cli-ios.md)) and macOS ([cli-desktop.md](cli-desktop.md)).

- A plugin's `.swift` files are one module named after the crate (`-` as `_`), built by `swiftc` with `SWIFT_FLAGS`.
  Each `.m` goes through `clang -fobjc-arc`, each `.mm` (Objective-C++, as React Native's modules) through `clang++
  -fobjc-arc -fcxx-modules -std=c++20`, with `-lc++` on the link once there is one. Swift does not see the plugin's
  Objective-C (no bridging header).
- Modules build in dependency order, and Swift may `import` the module of any plugin its crate depends on: a plugin
  whose Cargo.toml has `parallax-inlay` writes `import parallax_inlay`. Other plugins' modules are not on its path.
- `requires_info_plist`: keys the app must set in its own `info_plist`, each a reason text the OS shows when the
  plugin asks (`NSLocationWhenInUseUsageDescription`); the build fails naming a missing one (`PluginPlistKeyMissing`).
- `swift_conditions` (`{ "location-always" = "PARALLAX_LOCATION_ALWAYS" }`): with the crate's cargo feature on, its
  Swift builds with `-D PARALLAX_LOCATION_ALWAYS`, so `#if` code, and the frameworks it imports, are only in apps
  that turn the feature on (App Store review asks for a reason text for every protected API the binary names).
  Shaped after Prism's `BridgeFeatures::swift_flags`.
- `entitlements` from every plugin and the app's own crate are merged as `info_plist` is (lists join, other values
  must agree) into `Runner/Runner.entitlements`, which `CODE_SIGN_ENTITLEMENTS` names; without any, none is written.
- `extensions`: iPhone extensions built from the plugin's Swift by Xcode, as targets of their own
  ([ios-extensions.md](ios-extensions.md)).
- The deployment target is `ios.min_ios` or macOS 12.0. Newer APIs go behind `@available` and `if #available`.
- The objects go to the app's link through `cargo rustc`, whole: an `@objc` class nothing references stays in debug
  and release binaries. Their names carry a hash of the sources, so an edited file relinks the app (an edited `.h`
  alone does not).
- The Swift runtime is the OS's. The few back-deployed libraries (`Span` before iOS 26 and macOS 26) are embedded in
  the bundle's `Frameworks` by `swift-stdlib-tool` when the binary needs them.

---
*Last updated: 2026-12-15 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
