# App icon and splash screen

`[app.icon]` and `[app.splash]` port .NET MAUI's single-project resources (`MauiIcon`, `MauiSplashScreen`): one set
of SVGs and colours in [parallax.toml](cli-toml.md), drawn for every target by cargo-parallax with `resvg`
([icon.rs](../crates/cli/src/icon.rs), [splash.rs](../crates/cli/src/splash.rs)). Keys keep MAUI's attribute
names in TOML case. Sources and what was left out: [third_party/maui/PORTED.md](../third_party/maui/PORTED.md).

```toml
[app.icon]                 # MauiIcon
file = "appicon.svg"       # Include: the background when `foreground` is set, else the foreground
foreground = "appiconfg.svg"
foreground_scale = 0.65    # ForegroundScale (default 1.0)
color = "#512BD4"          # Color: fill under everything (default none: transparent)
tint = "#ffffff"           # TintColor: every foreground pixel takes this colour (default none)

[app.splash]               # MauiSplashScreen
file = "splash.svg"        # Include
color = "#512BD4"          # Color (default #ffffff)
base_size = [128, 128]     # BaseSize in points / dp / CSS px (default: the SVG's own size)
tint = "#ffffff"           # TintColor (default none)
```

`app.icon = "icon.svg"` still works as before (one SVG, its tile colour the top-left pixel); the table form is MAUI's.
Colours are `#rgb` or `#rrggbb` (`BadColour`); MAUI's `#aarrggbb` and named colours are not taken. Every file is
relative to `parallax.toml` and is read and parsed before the long build (`IconRead`, `IconInvalid` name the key).
`foreground_scale` must be above 0 (`BadForegroundScale`), `base_size` two sizes above 0 (`BadBaseSize`).

## Icon, per target

As MAUI's SkiaSharpAppIconTools draws it: `color`, then `file` fitted to the canvas, then the foreground fitted
times `foreground_scale`, centred and tinted. Without `color` the uncovered parts stay transparent, as in MAUI; the
App Store refuses transparent icons, so the iOS build warns when the 1024 px icon has any, and `color` fixes it. A
wrong key inside `[app.icon]` is named in the error (`ConfigSyntax`).

| Target | Files |
|---|---|
| Android | Per density (`DENSITIES`, the same as MAUI's tables): `ic_launcher.png` (48dp, the whole icon), `ic_launcher_background.png` and `ic_launcher_foreground.png` (108dp layers); `mipmap-anydpi-v26/ic_launcher.xml` with the foreground also as the themed (monochrome) layer. MAUI's foreground-only layer has no 72dp inset: use `foreground_scale` (MAUI suggests 0.65) |
| iOS | Every file of Flutter's AppIcon set (a superset of MAUI's sizes), the whole icon |
| macOS | `AppIcon.icns`, the whole icon filling each size (no 824/1024 grid, as MAUI's Mac Catalyst icons) |
| Web | `favicon-<n>x<n>.png` at MAUI's generic sizes (16, 32, 48, 128, 256, 512, 1024), linked and listed in the manifest |

## Splash, per target

The SVG fitted into `base_size`, centred on a `base_size` canvas of `color` and tinted. MAUI makes the PNG the
fitted size while its Android 12 drawable takes `base_size`'s aspect and fills it, stretching the image when the two
aspects differ; the `base_size` canvas keeps it undistorted. MAUI has no splash on desktops, so neither does
Parallax. Without `[app.splash]` every target keeps its plain launch screen.

| Target | What is written |
|---|---|
| Android | `values/parallax_splash.xml`: the colour and `Parallax.SplashTheme` (MAUI's `Maui.SplashTheme`: `windowBackground`, and with `target_sdk` ≥ 31 Android 12's `windowSplashScreenBackground` and `windowSplashScreenAnimatedIcon`); `drawable/parallax_splash.xml` (colour plus centred image), `drawable[-v31]/parallax_splash_image.xml` (the v31 one fits the image in 108dp, as MAUI), `drawable-<density>/parallax_splash_logo.png`. The manifest gives `ParallaxActivity` the theme |
| iOS | `Runner/Base.lproj/LaunchScreen.storyboard` from MAUI's storyboard ([SplashScreen.storyboard](../crates/cli/templates/ios/SplashScreen.storyboard)): the image centred at its point size on the colour; the image as `SplashImage.imageset` (1x, 2x, 3x) |
| Web | `splash.svg` next to `index.html`; `{{splash_css}}` in the page's style paints the colour and the SVG (a CSS mask for `tint`) under GPUI's canvas, which covers it from its first frame. An own `web.index` gets it only through `{{splash_css}}` |

Unlike MAUI's Activity, `ParallaxActivity` does not switch themes after launch: the splash stays the Android window
background under the app's surface.

## Fonts, images and raw assets

MAUI's `MauiFont`, `MauiImage` and `MauiAsset` are not ported: a GPUI app embeds fonts and images with
`include_bytes!` or an `AssetSource` and draws SVG at runtime, so the CLI has nothing to resize or register.
`web.assets` copies files for the web page.

---
*Last updated: 2026-12-10 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
