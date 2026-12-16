# parallax.toml

Up: [cli.md](cli.md)

Unknown keys and tables are errors. The `[app]` table is shared by every target; each target's own table is in its
doc: `[android]` [cli-android.md](cli-android.md), `[android.release]` [cli-android-release.md](cli-android-release.md), `[[app.file_types]]` [cli-file-types.md](cli-file-types.md),
`[ios]` [cli-ios.md](cli-ios.md), `[web]` [cli-web.md](cli-web.md), `[macos]` [cli-desktop.md](cli-desktop.md), `[shot]` [cli-shot.md](cli-shot.md).

| Key | Required | Default | Meaning |
|---|---|---|---|
| `app.name` | yes | | Launcher label, `CFBundleName`, the web page's title unless `web.title` |
| `app.id` | yes | | Android application id and Gradle namespace; Apple bundle id (no `_` on iOS), e.g. `io.github.xuckless.parallax.hello` |
| `app.icon` | no | none: each platform's default icon | SVG path relative to `parallax.toml`, rendered fresh each run ([icon.rs](../crates/cli/src/icon.rs)); or the `[app.icon]` table, .NET MAUI's MauiIcon (`file`, `foreground`, `foreground_scale`, `color`, `tint`): [cli-icon-splash.md](cli-icon-splash.md) |
| `app.splash` | no | none: plain launch screens | The `[app.splash]` table, MAUI's MauiSplashScreen (`file`, `color`, `base_size`, `tint`) on Android, iOS and the web: [cli-icon-splash.md](cli-icon-splash.md) |
| `app.version` | no | the Cargo package version | Flutter's `1.2.3+4` form: build name `1.2.3` (`versionName`, `CFBundleShortVersionString`), build number `4` (`versionCode` unless `android.version_code`, `CFBundleVersion`) ([version.rs](../crates/cli/src/version.rs)) |
| `[[widgets]]` | no | none | The app's home-screen widget kinds: `id`, `title`, `description`, `ios_families` (default `["systemSmall"]`), `android_min_size` (dp, default the smallest family's), `android_resize` (`none`, `horizontal`, `vertical`, `both`: the default). Needs [parallax-home-screen-widgets](../plugins/home-screen-widgets/README.md) ([home_screen_widgets.rs](../crates/cli/src/home_screen_widgets.rs)) |
| `[[controls]]` | no | none | Control Center buttons (iOS 18) and quick-settings tiles (Android): `id`, `title`, `action` (an `AppAction`'s name), `symbol` (SF Symbol), `android_icon` (a drawable), `opens_app` (default `false`). Needs [parallax-home-screen-widgets](../plugins/home-screen-widgets/README.md) |
| `app.assets` | no | none: no files | A directory, relative to `parallax.toml`, copied as-is into each build: the iOS `.app`, the APK's `assets/`, the web site, macOS `Contents/Resources`, next to the Linux and Windows binary ([cli-assets.md](cli-assets.md)) |

There is no `lib` or `bin` key: names come from the crate's targets in `cargo metadata`, so they cannot drift from
`Cargo.toml`.

```toml
[app]
name = "Hello"
id = "io.github.xuckless.parallax.hello"
icon = "../../assets/brand/parallax-app-icon.svg"

[app.splash]          # optional: cli-icon-splash.md
file = "splash.svg"
color = "#512BD4"

[android]
abis = ["x86_64"]
```

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
