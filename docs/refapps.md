# Reference apps

The look checks compare each look with its OS's own widgets ([looks-checks.md](looks-checks.md)). The references are
apps of ours (Apache-2.0) built on each OS's toolkit, showing examples/widgets' Gallery rows under the same ids,
rendered at test time on the runner: **no OS screenshot is ever committed or published**, only numbers (lead
decision Q7 A). [refapps/](../refapps/) is dev-only and never published.

| App | Toolkit | Look it stands for | Target | Status |
|---|---|---|---|---|
| [refapps/compose](../refapps/compose/) | Jetpack Compose Material 3 (baseline colours) | Matter | Android | built; every Gallery row and the Material catalogue |
| [refapps/swiftui](../refapps/swiftui/) | SwiftUI, one project for iOS and macOS | liquid27, laptop-liquid27 | iOS, macOS | builds (Xcode 27, both targets) |
| [refapps/winui](../refapps/winui/) | WinUI 3, unpackaged C# | Doors11 | Windows | written; first build in CI |
| [refapps/gtk](../refapps/gtk/) | GTK 4 + libadwaita (gtk4-rs, MIT), its own Cargo workspace | Donux | Linux | built; Gallery rows plus a 22-page catalogue, measured in GNOME 51 |

## Rules for a reference app

- One screen per Gallery screen, its rows in the Gallery's order, each widget's node carrying the Gallery's id where
  the platform's tree reports it (Compose: `testTag` with `testTagsAsResourceId`, which uiautomator reads as the
  resource id; SwiftUI: `accessibilityIdentifier`; WinUI: `AutomationProperties.AutomationId`; GTK: the buildable
  id, which GTK 4.24 reports as the accessible id, set by `named` with the widget name).
- The toolkit's stock widgets and default theme: the look is what we measure against.
- Light and dark from a launch argument: `am start --es appearance dark` (Compose), `-appearance dark` (SwiftUI, read
  from UserDefaults), `--appearance dark` (WinUI, GTK).
- A row of `REFAPPS` in [looks-checks.py](../scripts/looks-checks.py) says which looks it stands for, on which
  backends it runs, how each finds it and its launch arguments; [looks-checks.sh](../scripts/looks-checks.sh)
  builds it (`--ref compose|swiftui|winui|gtk`) and installs it or exports its binary as `REFAPP_BIN`.
- Where a toolkit has no stock widget (iOS check boxes and radios, Adwaita's outline button) the app draws the nearest
  stock thing (SF Symbols, the default button) and says so in a comment; the rows still carry the Gallery's ids.

## Compose

Built by `scripts/looks-checks.sh … android --ref compose` in `target/refapps/compose/` with cargo-parallax's
Gradle wrapper ([crates/cli/templates/android/gradle/wrapper](../crates/cli/templates/android/gradle/wrapper/), Gradle
9.8.2), AGP 9.5.3, Kotlin 2.5.0, the Compose BOM 2026.12.00 (material3 1.5.0, Compose UI 1.13.1), activity-compose
1.13.0 and compileSdk 37.2 (`platforms;android-37.2`; Compose UI 1.13's AAR asks for 37.1 or newer). Versions as of
2026-12-04 from Google's Maven (`compose-bom/maven-metadata.xml`, the BOM's POM, the AARs' `aar-metadata.properties`),
the [AGP release notes](https://developer.android.com/build/releases/gradle-plugin) and the SDK repository
(`repository2-3.xml`). Gradle runs with four workers and 2 GB and is stopped after the build.

Besides the Gallery, [Catalogue.kt](../refapps/compose/src/main/kotlin/io/github/xuckless/parallax/refapp/Catalogue.kt)
draws every stock Material 3 component and its static states, a page each (`am start --es page <name>`: actions,
inputs, containers, bars, dialog, menu, sheet, snackbar, tooltip, date, time, drawer, and `motion`, live controls
for recordings), with Google's Compose Material Catalog sample as the checklist. examples/widgets' Catalogue screen
draws the same pages under the same ids; gallery.json's rows with `"refs": ["compose"]` shoot them (the reference
app gets the page as its `page` extra, ours taps `cat-<page>`).

## SwiftUI, WinUI, GTK

- SwiftUI: [Gallery.xcodeproj](../refapps/swiftui/Gallery.xcodeproj/project.pbxproj) holds one target for
  `iphoneos`, `iphonesimulator` and `macosx`; `xcodebuild -project … -scheme Gallery -sdk iphonesimulator|macosx
  CODE_SIGNING_ALLOWED=NO build` (the CI job `looks-swiftui` and looks-checks.sh run it).
- WinUI: `dotnet build refapps/winui/Gallery.csproj -c Release -p:Platform=x64` (Windows App SDK 1.7, unpackaged, self
  contained); AutomationIds are what UI Automation reports (a11y-uia.ps1).
- GTK: gtk4-rs 0.11 and libadwaita-rs 0.9 need GTK ≥ 4.20 and libadwaita ≥ 1.9 dev files; the
  [Containerfile](../refapps/gtk/Containerfile) gives Fedora 45's (GTK 4.24.2, libadwaita 1.10.0, GNOME Shell 51).

Build checks so far: Compose assembles (AGP 9.5.3, BOM 2026.12.00); SwiftUI builds for the iOS simulator and macOS; GTK builds and
runs in its container; WinUI has not been built (no .NET here): the end phase's CI run is its first.

## Measuring GNOME

[gtk-ref.sh](../scripts/gtk-ref.sh) `measure|record [page…]` builds the container image if missing, then runs the GTK
app in it (`--pid=host --network=host`, the repo mounted) under its own headless mutter with a private
`XDG_RUNTIME_DIR`: it never touches the host's display. `--page <name>` picks a page of
[pages.rs](../refapps/gtk/src/pages.rs) (the Gallery, or the catalogue: every stock GTK 4 and libadwaita widget and
state, checked off against Adwaita Demo and GTK Widget Factory, both LGPL and read as a list only). `--measure` writes
each page as GTK's renderer draws it plus every node's bounds, colour and font (popovers to their own files);
`--record` writes a motion's frames at the frame clock after 400 ms of still frames. Output stays in
`target/gtk-ref/`; [gtk-ref-measure.py](../scripts/gtk-ref-measure.py) prints fills, radii, fonts and motion timings
from it ([looks-donux.md](looks-donux.md)). To add a page: a row in `PAGES` and its twin in the widgets example's
[catalogue.rs](../examples/widgets/src/catalogue.rs).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
