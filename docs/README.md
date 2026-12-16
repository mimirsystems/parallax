# Parallax docs

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

How Parallax's code works. Using Parallax? Read the [user guide](../guide/README.md). Rules live in [AGENTS.md](../AGENTS.md); what is open on purpose in [known-gaps.md](known-gaps.md), what shipped in [CHANGELOG.md](../CHANGELOG.md). Agents building an app: [SKILL.md](../skills/parallax/SKILL.md).

Rules for changing this repo, linked from AGENTS.md:

| Rule file | Covers |
|---|---|
| [rules/gaps.md](rules/gaps.md) | What is ours and what is GPUI's, per area |
| [rules/porting.md](rules/porting.md) | Porting from Flutter and other sources: what is ported how, porting rules 1–11 |
| [rules/patches.md](rules/patches.md) | Upstream and patch rules 1–14: `upstream/`, patch size and header, licences, the fork, filing paused |
| [rules/code-style.md](rules/code-style.md) | Caveman Code, the hard rules and their allowed globals, errors, tests |
| [rules/decisions-gpui.md](rules/decisions-gpui.md) | Settled: the fork, upstream source and sync, toolchain, renderers, text, releases |
| [rules/decisions-platforms.md](rules/decisions-platforms.md) | Settled: minimum OS, Android glue, fonts and emoji, iOS text, touch, platform feel |
| [rules/decisions-product.md](rules/decisions-product.md) | Settled: what Parallax is, widgets, OS looks, inlays and islands, motion, accessibility, CLI, features as crates |
| [rules/repo-layout.md](rules/repo-layout.md) | What every directory holds |
| [rules/writing-docs.md](rules/writing-docs.md) | Length, links, footers, and keeping what agents load small |
| [rules/workflow.md](rules/workflow.md) | Finishing a change, agents, releases, the memory budget, the owner's Mac |

For app developers, start here:

| Doc | Covers |
|---|---|
| [getting-started.md](getting-started.md) | Rust toolchain, installing cargo-parallax, the app crate's entry points, parallax.toml, running hello; links to each target |
| [new-app.md](new-app.md) | Your own app from nothing on crates.io's `parallax`: toolchain, Cargo.toml, parallax.toml, build; there is no app generator |
| [new-app-code.md](new-app-code.md) | The first app's `main.rs` and `lib.rs`: `launch`, `open_window`, a button, the theme, Android's and the web's entry points, web fonts |
| [getting-started-android.md](getting-started-android.md) | Android: SDK, NDK, Java, an emulator, `run android`, release signing in short, common errors |
| [getting-started-ios.md](getting-started-ios.md) | iOS: Xcode, the simulator, running on your own device with only the team id, common errors |
| [getting-started-web.md](getting-started-web.md) | The web: wasm-bindgen-cli at the lock file's version, `run web`, deploying the built site, common errors |
| [getting-started-macos.md](getting-started-macos.md) | macOS: the command line tools, the `.app`, `[macos]` keys, `touch_native` and Sidecar, common errors |
| [getting-started-windows.md](getting-started-windows.md) | Windows: the MSVC Build Tools, `run windows`, touch and pen, WebView2 native views, common errors |
| [getting-started-linux.md](getting-started-linux.md) | Linux: system packages per distro, Wayland and X11, `run linux`, touch, common errors |
| [touch-and-mouse.md](touch-and-mouse.md) | The touch → mouse rule for app code: what a tap, pan, long press and pinch become, `pointer_source`, opting out with `.on_touch` (deepest wins) |
| [platform-feel.md](platform-feel.md) | The behaviour table in short (slop, scrolling, overscroll, haptics, touch targets per target) and overriding it with `parallax::set_gesture_tuning` |
| [facade-app.md](facade-app.md) | The ten-line app: `parallax::app("Hello", Hello::new)` and `android_app!`, what it sets up, the window chrome per target, the web's fallback font |
| [app-opened.md](app-opened.md) | One way in and one list of actions: `on_app_opened`, `AppOpened`, `OpenedBy`, `AppAction`, links on every target and Android's from the Activity's intent |
| [run-without-a-window.md](run-without-a-window.md) | The app's setup apart from its window: `run_with_window_when_shown`, `android_main!`, Android's `ParallaxStartWithoutWindow`, iOS's launch before a scene (patch 0223) |
| [facade.md](facade.md) | The one crate apps and plugins depend on: `parallax::gpui`, the short module names, the prelude, `test-support`, GPUI's macros through the facade (patch 0123), the dependency check |
| [widgets.md](widgets.md) | `parallax-widgets` overview: its modules and the shared one-rule modules, start-up (`init`, `Theme::set`, `Root`), how a widget reads the theme, how to add a widget |
| [widget-harness.md](widget-harness.md) | The dev widget harness: blueprint canvas, rulers, loupe, part bounds, the motion timeline and alignment report, owner notes |
| [icons.md](icons.md) | Icons: the whole Lucide set as path data, its generator and how to update Lucide, IconStyle, overriding and adding icons, morph pairs |
| [command-palette.md](command-palette.md) | `parallax-command-palette`: the command palette on `TextField` and the kit base list |
| [data-table.md](data-table.md) | `parallax-data-table`: the virtualized data table, `Theme::table`, row menus |
| [code-editor.md](code-editor.md) | `parallax-code-editor`: the code editor's engine (rope buffer, wrapping, folding, selections, undo, search, completions), highlighting, `Theme::code`, what is left out |
| [syntax-highlighting.md](syntax-highlighting.md) | `parallax-syntax-highlighting`: tree-sitter grammars by feature, syntect, the rope helpers; shared by the editor, rich text and the diff viewer |
| [rich-text.md](rich-text.md) | `parallax-rich-text`: Markdown and HTML drawn as selectable, streaming text; what is left out |
| [diff-viewer.md](diff-viewer.md) | `parallax-diff-viewer`: a read-only, virtualized patch view with highlighting, folding, selection and conflict resolution |
| [dock-panels.md](dock-panels.md) | `parallax-dock-panels`: dockable panels, tab groups and side and bottom docks, `Theme::dock` |
| [kit-base.md](kit-base.md) | `parallax-kit-base`: GPUI Kit's variable-size virtual list and unstyled table parts |
| [charts.md](charts.md) | `parallax-charts`: line, area, bar, pie, radar, candlestick and sankey charts, `Theme::charts`, the `kit_glue` module |
| [tree.md](tree.md) | The tree view: `TreeState`, `UnstyledTree`, the themed `Tree` on `ListRow`, `Scrollbar` and `ContextMenu`, what is left out of GPUI Kit's |
| [test-kit.md](test-kit.md) | `parallax::test` (feature `test-support`): render a view headless and click, type, scroll, drag and query it; ported from GPUI Kit |
| [i18n.md](i18n.md) | Languages: the app's language as one global following the OS, `rust-i18n` for the app's text, the widgets' own text per language, numbers, dates and units ported from Native Shell, the `language-xx` features |
| [widgets-generic.md](widgets-generic.md) | The generic widgets as value-in, closure-out builders (`widgets::generic::{Switch, Slider, Button, …}`): Flutter's controlled pattern, the keyed state, text and the IME, what is not covered |
| [widgets-choice.md](widgets-choice.md) | The generic checkbox, radio group, segmented control, button group, split button and spin button: shared kit, harness subjects |
| [hackable-widgets.md](hackable-widgets.md) | The generic widgets as a brand baseline: every number a named field with a derived default (base, metrics, tuning), instance over theme over derived, the elastic slider and switch as examples |
| [web-islands-guide.md](web-islands-guide.md) | Building a website with Parallax: an HTML shell with `<parallax-island>`s, why it beats a Parallax shell, the attributes, page settings, the live-window limit |
| [native-islands.md](native-islands.md) | Parallax inside an existing app: `parallax::native_islands!`, `ParallaxNativeIsland` in SwiftUI and Compose, messages, the library builds |
| [native-islands-ios.md](native-islands-ios.md) | Islands on iOS: the Swift package, how a view hosts a GPUI window, patch 0189 |
| [native-islands-android.md](native-islands-android.md) | Islands on Android: the AAR, `ParallaxNativeIslandView`, `ParallaxActivityHost` for plugins |
| [native-islands-macos.md](native-islands-macos.md) | Why macOS has no islands, and the route for later |
| [motion.md](motion.md) | `parallax-motion` overview: its modules, what of GPUI it builds on, the rules every module keeps (no idle frames, reduce motion, ledgers) |
| [native-views-guide.md](native-views-guide.md) | Native views for app code: what each target takes, using the handle, who gets the pointer, the example |
| [looks.md](looks.md) | `parallax-looks`, the OS looks plugin: the `Look` enum, one theme module per look, how the demo's `--look` maps to it. |
| [looks-matter.md](looks-matter.md) | The Matter look: colour scheme from a seed (HCT), the role map, type ramp, sizes, parts and motion, and where each value comes from. |
| [looks-matter-expressive.md](looks-matter-expressive.md) | Matter for the Expressive and navigation pieces (button group, split button, floating toolbar, loading indicator, wide rail, carousel, search bar, drawer, bottom app bar, snackbar, time dial), each value measured. |
| [looks-liquid27.md](looks-liquid27.md) | The liquid27 look (iOS 27): its colour, type, size, material, part and motion groups, the glass rows, what is still missing. |
| [looks-laptop-liquid27.md](looks-laptop-liquid27.md) | The laptop-liquid27 look: palette, sizes, glass rows, parts, the sidebar's OS backdrop, tests. |
| [looks-doors11.md](looks-doors11.md) | The Doors11 look (Windows 11): sources, token mapping, acrylic and Mica, the wrapper helpers, what is measured. |
| [looks-donux.md](looks-donux.md) | The Donux look, measured from GNOME 51 (GTK 4.24.2, libadwaita 1.10.0): sizes, colours, corners, type and motion with their sources, the checks, findings and what is not matched yet. |
| [inlay.md](inlay.md) | `parallax-inlay`: OS views as elements; the engine (lifecycle table, pools, one batch per frame, synchronous measure), objects, hosts, fallbacks |
| [inlay-specs.md](inlay-specs.md) | A kind's spec file: its keys, types and names |
| [inlay-generated.md](inlay-generated.md) | What `cargo parallax inlays` generates from a spec: the Rust an app and a kind use, the Swift and Kotlin base classes, each type in each language |
| [cli-inlays.md](cli-inlays.md) | `cargo parallax inlays`: the three generated files, `--check` |
| [inlay-apple.md](inlay-apple.md) | Inlays on iOS and macOS: the Swift host and runtime, SwiftUI hosting, glass, the controls and chrome |
| [inlay-apple-glass.md](inlay-apple-glass.md) | Glass over inlays on iOS and macOS: where each kind's picture comes from, what it costs |
| [inlay-media.md](inlay-media.md) | What each OS does behind the web, video, map, camera, PDF and pay inlays |
| [inlay-media-android.md](inlay-media-android.md) | The media inlays on Android: WebView, Media3, Google Maps, CameraX and ML Kit, the OS's PDF renderer, Google Pay; what an app declares |
| [inlay-media-web.md](inlay-media-web.md) | The media inlays in the browser: iframes, `<video>`, MapLibre GL JS, getUserMedia, the browser's PDF viewer, and what other sites' pages can't report |
| [inlay-linux.md](inlay-linux.md) | Inlays on Linux: WPE WebKit, GStreamer, the camera portal, PDFium and MapLibre in Wayland surfaces; what the system must have |
| [inlay-windows.md](inlay-windows.md) | Inlays on Windows: WebView2, Media Foundation, PDFium and MapLibre as visuals in GPUI's DirectComposition tree; what an app ships |
| [inlay-android.md](inlay-android.md) | Inlays on Android: the Kotlin host and runtime, Compose hosting, the controls and chrome |
| [inlay-android-glass.md](inlay-android-glass.md) | Glass over inlays on Android: `PixelCopy` pictures, what they cost, what stays a plain colour |
| [native-view-android-groups.md](native-view-android-groups.md) | How Android moves a scroll group of native views with GPUI's own frame, and what older versions and TalkBack get |
| [plugin-3d.md](plugin-3d.md) | `parallax-3d`, the 3D plugin: `Viewport3d` and the `Renderer` trait, a wgpu surface in a native view per target, the frame loop in GPUI's paint, the limits (nothing blends over the 3D) |
| [plugin-3d-checks.md](plugin-3d-checks.md) | The 3D checks: `3d-checks.sh wayland` and `web`, what each row reads from screenshots and logs, the results per target |
| [plugin-style.md](plugin-style.md) | `parallax-style`, CSS and Tailwind ideas on GPUI: `.transition(Props, t)` with `@starting-style`, Tailwind variants (`.data`, `.at`, `.dark`, `.motion_reduce`), the web → Parallax tables |
| [plugin-style-motion.md](plugin-style-motion.md) | `parallax-style` motion: `.layout_id` / `.morph_layout` shared-element morphs (FLIP), stagger, keyframes with repeat modes, scroll and view timelines |
| [system.md](system.md) | `parallax-system`, the native OS UI plugin: one call per item (alert, sheets, menus, menu bar, date, share, files, photos, colour), its errors, routes, the one-presentation slot and the widget fallbacks |
| [system-routes.md](system-routes.md) | The system UI route table per item and target (native, fallback, unsupported), how to change one |
| [system-checks.md](system-checks.md) | The system UI checks: the example's table, its OS step verbs (ported from Appium), the Linux portal mock, `widgets-checks.sh --app system` |
| [system-ios.md](system-ios.md) | The system UI on iOS: which UIKit controller each item shows and the React Native libraries ported for it, presenting and iPad popovers, what differs by UIKit's design, the idb check rows |
| [system-macos.md](system-macos.md) | The system UI on macOS: NSMenu popups, context menus and action sheets, the NSDatePicker popover, NSSharingServicePicker, NSColorPanel; deferred tracking loops, answers, the `ax` checks |
| [system-android.md](system-android.md) | The system UI on Android: the list dialog action sheet, PopupMenu at a point, the date and time dialogs, the share chooser with a FileProvider, the photo picker; the JNI seam, the ports and their Robolectric tests |
| [system-windows.md](system-windows.md) | The system UI on Windows: TrackPopupMenuEx menus and action sheets, the HMENU menu bar, ChooseColorW, the share window, upstream's TaskDialog and file dialogs; the UIA checks from the desktop root |
| [system-web.md](system-web.md) | The system UI on the web: file input, `showSaveFilePicker` or `<a download>`, `showPicker()` on date, time and colour inputs, `navigator.share`; the user-activation rule, probes, and the Playwright checks (filechooser, download, init-script spies) |
| [ios-extensions.md](ios-extensions.md) | iPhone extensions (widgets, notification services, share) a plugin declares, as targets of the Runner project |
| [plugins-apple.md](plugins-apple.md) | How plugins' Swift and Objective-C are built for iOS and macOS, and how one plugin's Swift imports another's |
| [plugins-android.md](plugins-android.md) | Android plugin Java: `ParallaxActivity` result and destroy listeners (Flutter's `ActivityPluginBinding` shape), request codes |
| [plugins.md](plugins.md) | Writing a plugin: depend on `parallax` only, `cargo parallax new --plugin`, `[package.metadata.parallax]` native code (Java, Swift, manifest and Info.plist), the sample plugin's results |
| [plugins-pilot.md](plugins-pilot.md) | The sample plugin's check on each target and its results |
| [passkeys.md](passkeys.md) | Passkeys: the three calls, what the app's domain must serve (apple-app-site-association, assetlinks.json), the entitlement, each target's limits |
| [services-desktop.md](services-desktop.md) | The 0.10 desktop crates: tray icon, app lifecycle, updater, global shortcuts, media keys; what each depends on and adds to an app |
| [services-every-app.md](services-every-app.md) | The 0.10 crates every app can add: app storage (settings, folders, secrets), device and network info |
| [services-accounts.md](services-accounts.md) | The 0.10 crates about the person: web sign-in, device account sign-in, purchases, biometric unlock, store review, screen control, print |
| [services-phone.md](services-phone.md) | The 0.10 crates that reach people: permissions, notifications, push |
| [cli-file-types.md](cli-file-types.md) | `[[app.file_types]]`: the files the app opens, per target, arriving as `AppOpened { by: File }`; dragging files out |
| [services-opened.md](services-opened.md) | The 0.10 crates that let the OS open the app with something: shared content, voice assistant actions, system search, the app's file types |
| [services-background.md](services-background.md) | The 0.10 crates that work while the app is closed: background tasks, long-running tasks, location, background location, app icon |
| [api-stability.md](api-stability.md) | From 0.4.0: Tier A (Parallax's API) and Tier B (GPUI), semver per line, what counts as breaking, deprecation over two lines, `release/0.N` branches |
| [compatibility.md](compatibility.md) | Each line's fork version, upstream commit, Rust toolchain and minimum iOS and Android |
| [migration-template.md](migration-template.md) | The template every breaking line's `docs/migrations/0.N.md` starts from |
| [migrations/0.4.md](migrations/0.4.md) | Moving an app or plugin from 0.3 to 0.4: one `parallax` dependency, `#[non_exhaustive]` types, renames, the GPUI sync's breaks |
| [migrations/0.6.md](migrations/0.6.md) | Moving an app or plugin from 0.4 to 0.6: font sizes into the type ramp `theme.text`, the theme sheet, the material renderer's GPUI changes |
| [migrations/0.8.md](migrations/0.8.md) | Moving an app or plugin from 0.7 to 0.8: `transform` on `Style`/`StyleRefinement`, `transformation` on scene primitives, `Window::paint_transform` deprecated |
| [migrations/0.10.md](migrations/0.10.md) | Moving an app or plugin from 0.9 to 0.10: wgpu 31, GPUI `dbda355`, Android API 36 by default, `CliError::ToolsMissing`, the `android_main!` hooks |
| [migrations/0.9.md](migrations/0.9.md) | Moving an app or plugin from 0.8 to 0.9: `parallax-native-ui` is `parallax-system`, `parallax-presets` is `parallax-looks` (old crates are shims for one line) |
| [migrations/0.7.md](migrations/0.7.md) | Moving an app or plugin from 0.6 to 0.7: async `open_window`, AccessKit 0.25, elastic widgets filling their column, `ScrollModel`'s new fields |
| [credits.md](credits.md) | What Parallax ports from Flutter, Flutter's website, Chromium, React Native, winit, page-lifecycle and GPUI Kit, what it reads as references, bundled files, the ledgers and NOTICE |

How the code works:

| Doc | Covers |
|---|---|
| [flutter.md](flutter.md) | Recording Flutter ports in the ledger, port vs oracle, bumping the pinned tag with flutter-diff.sh |
| [upstream.md](upstream.md) | upstream/: zed-industries/gpui at a pinned commit, apply-patches.sh, sync-upstream.sh, fixing patches that stop applying |
| [upstream-notes.md](upstream-notes.md) | Facts about upstream GPUI, Flutter and their crates found along the way, with the commit; read at every sync |
| [upstream-notes-2.md](upstream-notes-2.md) | Upstream notes continued: the rows after upstream-notes.md |
| [upstream-drift.md](upstream-drift.md) | The weekly report-only CI job: GPUI main vendored, every patch rebased onto it, the fork branch built, drift listed; how to read it |
| [zed-fork.md](zed-fork.md) | Our GPUI fork's `parallax` branch (xuckless/gpui; patches in GPUI's layout, for upstream PRs), rebuilding it with sync-fork.sh, and how it differs from the published fork crates |
| [gpui-fork-crates.md](gpui-fork-crates.md) | The published `parallax-gpui*` fork crates: the `forks` name table, fork-crates.sh, fork-version.sh, publish-fork.sh, CI checks |
| [accesskit-fork-crates.md](accesskit-fork-crates.md) | The `parallax-accesskit-*` fork crates (macOS, Windows, Linux's unix and atspi-common): pristine copies and patches in third_party/accesskit/, versions, making a patch, sync |
| [gpui-fork-versions.md](gpui-fork-versions.md) | Fork crate version scheme: GPUI release and main-snapshot forms, their SemVer order (and the caveat against 0.3.16-parallax.8), revision bumps, fork-version-order.py |
| [patches.md](patches.md) | Writing, numbering and making patches |
| [patch-list.md](patch-list.md) | The patch table, 0001–0046: one row per patch (core, touch, gestures, text input, OS settings) |
| [patch-list-native-a11y.md](patch-list-native-a11y.md) | The patch table, 0047–0095: native views and accessibility |
| [patch-list-motion.md](patch-list-motion.md) | The patch table, 0096 on: motion hooks, the widgets' accessibility setters, later core fixes |
| [patch-list-native-views.md](patch-list-native-views.md) | The patch table, 0180 on: native view shapes, input, scrolling and focus, islands |
| [motion-layout-hooks.md](motion-layout-hooks.md) | Patches 0096–0098: bounds history (`record_bounds`, `previous_bounds`), the hero flight layer from upstream `deferred`, public subtree opacity, paint transforms (uniform scale and translation, no renderer change); how motion uses them, limits |
| [paint-transform-affine.md](paint-transform-affine.md) | Patches 0176–0178: rotation, skew, non-uniform scale and mirroring for paint transforms, CSS/Tailwind `transform` methods on every `Styled` element, the per-renderer shader path, clipping and hitboxes that follow |
| [os-dialogs.md](os-dialogs.md) | Patches 0128–0131: file-type filters on path prompts, the iOS alert, document picker and iPad menu bar; what each platform does with them |
| [hdr.md](hdr.md) | Patch 0160: HDR windows and colours brighter than white: `WindowOptions::dynamic_range`, `Background::brightness`, `Window::hdr_headroom`, the Metal float surface, checks |
| [hdr-images.md](hdr-images.md) | Patch 0162: HDR images: PNG (`cICP`), AVIF and gain map JPEG decoding, tone mapping to the window's headroom (BT.2390 EETF), the `Rgba16Float` atlas tiles, checks |
| [live-images.md](live-images.md) | Patches 0214-0216: pictures that change without a redraw (video, camera, HDR frames), and glass that refracts native views |
| [material.md](material.md) | Patch 0150: backdrop materials (`Styled::backdrop`, `BackdropMaterial`), the tier table, how the scene orders a backdrop |
| [material-layout.md](material-layout.md) | Patch 0150 for renderer patches: the `PaintBackdrop` instance layout and material rows, the plan to draw, how `CornerShape` packs, the test platform's hooks |
| [material-groups.md](material-groups.md) | Patch 0158: backdrop groups (smooth-union merge, one batch per group), glow from a press point, morph between two rects, the blur mask; the source's light curves |
| [material-wgpu.md](material-wgpu.md) | Patch 0151: backdrop materials on wgpu (Vulkan, GL, WebGPU, WebGL2): capture, blur pyramid, reuse by hash, the opaque-prepass cut, the off-screen frame, GPU tiers |
| [material-metal.md](material-metal.md) | Patch 0152: backdrop materials on Metal (macOS, iOS): capture from the drawable, the per-batch pyramid and its reuse, depth across a split, GPU tiers, GPU time per frame and per pane |
| [corner-shapes.md](corner-shapes.md) | Patch 0155: `CornerShape::Continuous` (iOS's continuous corner, a quarter superellipse): the maths, how quads, shadows, backdrop materials and material shaders draw it, its cost |
| [material-goldens.md](material-goldens.md) | The backdrop golden set every renderer is held to: `gpui::material_goldens` rows, the ΔE rule, adding a row |
| [material-shaders.md](material-shaders.md) | Patch 0154: an app's own WGSL as a backdrop (`register_material_shader`, `CustomMaterial`): the versioned prelude, typed errors, naga to MSL and HLSL, pipeline caches, reading the backdrop, the fallback |
| [material-shaders-renderers.md](material-shaders-renderers.md) | Patch 0154 per renderer: wgpu, Metal and Direct3D 11 compile and cache material shaders, the binding table, reading the backdrop through the built-in capture, measured cost |
| [material-directx.md](material-directx.md) | Patch 0153: backdrop materials on Direct3D 11: capture of the reach rect, the mip pyramid, the material shader, the reuse key, the opaque pass cut, GPU tier, acrylic as a row, tests |
| [material-cache.md](material-cache.md) | Patch 0156: the capture plan every renderer draws (regions per far-apart pane, a later batch reading an earlier capture), the pyramid cache by key (LRU, 32 MiB bound), the frame-time governor, measured numbers |
| [core-patches.md](core-patches.md) | Core patches 0003–0005, 0008, 0010 and 0014: pointer source, on_touch opt-out, TextInputConfiguration keyboard fields, composition ended on focus loss, the app's gesture tuning |
| [pointer-source.md](pointer-source.md) | Patch 0003: `Window::pointer_source()`, how core and each backend set the device and synthesized flag, the web pen limit |
| [gesture-tuning.md](gesture-tuning.md) | Patches 0014 and 0019: `App::set_gesture_tuning` for new windows, `Window::set_gesture_tuning` retunes an open one (Android's device touch slop), their tests |
| [velocity-tracking.md](velocity-tracking.md) | Patch 0011: Flutter's velocity trackers and least-squares solver ported into GPUI, the kinds, which platform gets which, the ported tests |
| [native-view.md](native-view.md) | Native views on every target: one `NativeView` API, the renderer's hole (Metal, wgpu patch 0047), the alpha mode, who gets input (`NativeViewPointerInput`, patch 0180), placement in step |
| [native-view-hole.md](native-view-hole.md) | How each renderer (Metal, Direct3D 11, wgpu patch 0047) cuts a native view's hole in paint order, when the surface blends and how the alpha mode is logged, the hole inset, the hole test |
| [native-view-gate.md](native-view-gate.md) | The NativeView gate (0.1.10): every target's acceptance rows from issue #1, the check that proves each with its measured numbers, what the owner still owes, the verdict |
| [native-view-placement.md](native-view-placement.md) | Patch 0050's `native_view_placement`: the one copy of what every backend shows of a painted view (visible part, rounding for a coarser grid, hole inset, background colour) and what shows when no view asks for a colour |
| [native-view-style.md](native-view-style.md) | Patches 0180-0187: a native view's shape, its side of GPUI's content, who wins a touch on it, scroll groups |
| [native-view-shared-input.md](native-view-shared-input.md) | Who gets a scroll or a finger over a native view that shares its input with the page |
| [native-view-web-input.md](native-view-web-input.md) | Patches 0207–0208: who gets the wheel and the finger over an HTML element in an app, and what each browser allows |
| [native-view-focus.md](native-view-focus.md) | Keyboard focus between GPUI and native views, one text input owner, views under a modal, the first press |
| [native-view-wayland.md](native-view-wayland.md) | Patches 0053–0055: the app's `wl_surface` as a subsurface below the window (Chromium's port), every buffer committed through `NativeViewBuffers` (one lock with GPUI's crop), the underlay colour, stacking in paint order, sync only for placement frames, clipped views cropped |
| [native-view-web.md](native-view-web.md) | Patches 0066–0069: NativeView on the web, a DOM element (iframe, video, canvas) under GPUI's canvas, Flutter's slot lifecycle, the `pointer-events` toggle and shields, placement from the core, focus |
| [native-view-web-checks.md](native-view-web-checks.md) | The web native-view checks (web-checks.mjs native-view suite): content per screenshot, input, focus, page around an offset canvas, results in Chromium and Firefox |
| [web-webgpu.md](web-webgpu.md) | Patch 0072: the WebGPU canvas probe (a test clear read back) and the WebGL2 fallback, the Chromium/NVIDIA configurations that show WebGPU black |
| [desktop-a11y.md](desktop-a11y.md) | Desktop accessibility: what the AccessKit adapters do on Linux, Windows and macOS, patches 0079-0081, 0091-0092 and the AccessKit fork's fixes, the gaps left, the macOS owner check |
| [desktop-a11y-native-views.md](desktop-a11y-native-views.md) | Native views in the desktop accessibility tree: macOS's NSView in reading order, a WebView2 page's UIA provider, grafts on Wayland (patch 0093) |
| [a11y-checks.md](a11y-checks.md) | `scripts/a11y-checks.sh`: AT-SPI (pyatspi), UI Automation and AX dumps of upstream's examples/a11y.rs, hello and native-view, compared with tables, with actions and announcement events; private D-Bus and AT-SPI bus, CI rows |
| [native-view-wayland-checks.md](native-view-wayland-checks.md) | `scripts/wayland-native-view-checks.sh`: the Wayland NativeView acceptance checks in a private headless GNOME Shell (pixels, input, frame counts, in step while moving, clipped; `--mesa-compositor` puts the Shell on Mesa), locally and in CI's `linux-touch` |
| [desktop-touch-linux.md](desktop-touch-linux.md) | Linux touchscreens: Wayland `wl_touch` (patch 0022) and X11 XInput 2 touch (patch 0023), both from winit, as `TouchEvent`s; the shared event clock, ids, selection by XInput version, emulated pointer events, cancels, seats, tests |
| [touch-time-stamps.md](touch-time-stamps.md) | `TouchEvent::timestamp`, the platform's event time on GPUI's clock, how Android, iOS and the web fill it, what reads it (velocity tracking), the fallback to dispatch time |
| [desktop-touch-windows.md](desktop-touch-windows.md) | Patch 0021: Windows touch and pen (`WM_POINTER`, ported from winit) as `TouchEvent`s, dropping the mouse copies Windows makes, pen hover, cancels, time stamps, the pure `pointer.rs` and its host tests |
| [native-view-windows.md](native-view-windows.md) | Patches 0056–0058: NativeView on Windows, the app's composition swap chain under GPUI's through DirectComposition, the hole, GPUI's frame through a DComp surface while a view shows (exact placement, its copy cost), alpha mode, CEF's hand-over, the CI checks |
| [native-view-webview2.md](native-view-webview2.md) | Patch 0071: a WebView2 page as a NativeView, GPUI's DirectComposition device, sending the mouse and focus to the page, the CI checks |
| [windows-touch-harness.md](windows-touch-harness.md) | Touch on Windows: touch-inject (synthetic touch and pen, mouse clicks, display scale), the Windows traces, windows-touch-checks.sh's runtime checks and what they found, the CI job |
| [desktop-touch-macos.md](desktop-touch-macos.md) | Patches 0024–0026: direct touch on macOS 27 (touchscreen Macs, Sidecar iPads): the AppKit touch APIs, the touch recognizer on GPUIView, limits |
| [desktop-touch-macos-emulation.md](desktop-touch-macos-emulation.md) | macOS touch without a touch Mac: emulation and `NSIsTouchNative` |
| [scale-and-overscroll.md](scale-and-overscroll.md) | Patch 0015: Flutter's scale (pinch/rotate) recognizer and glow and stretch overscroll state on 0012's physics; how to drive them, and how pinch and overscroll wire them |
| [pinch.md](pinch.md) | Patch 0016: touch pinch through upstream's `on_pinch` / `PinchEvent`, the pinch arena's states (which element and fingers pinch), each platform's multi-touch path, the trace tests |
| [overscroll.md](overscroll.md) | Patch 0017: bounce, stretch and glow in `div` scroll containers, chosen by `GestureTuning::overscroll` from the behaviour table, the per-container `.overscroll(..)`, the ported `ScrollPosition` glue, limits and tests |
| [patch-tests.md](patch-tests.md) | patch-test.sh: running GPUI's own lib tests (every patch's tests) on the fork crate, stand-in fonts, skipped tests, the CI job |
| [gesture-recognizers.md](gesture-recognizers.md) | Patch 0013: Flutter's recognizer tests as table rows through the test platform, the tuning, slop, per-target tap-count and fling-distance fixes, the touch trace format for trace replay |
| [many-fingers.md](many-fingers.md) | Patch 0213: any number of fingers at once, how they share a scroll view, the tests |
| [touch-drag.md](touch-drag.md) | Patches 0044–0045: claiming a touch drag at touch down or competing for it past the slop (Flutter's tap-and-drag recognizers), the slop per `TouchDragKind`, who uses it, the tests |
| [touch-drag-axis.md](touch-drag-axis.md) | Patch 0170: every element under a touch competes for its drag on its own axis, the innermost per kind; the axis the finger moves along picks the winner (Flutter's arena) |
| [patch-translation.md](patch-translation.md) | patch-paths.sh: vendored ↔ GPUI repository layout, refused files, manifest twins in patches/gpui/, the crate table |
| [platform.md](platform.md) | Target → platform table, how an app gets its GPUI platform, adding a target, errors on unsupported targets |
| [api-surface-core.md](api-surface-core.md) | What the core crates (platform, android, ios, web) expose, what is hidden, `#[non_exhaustive]` rules, GPUI types our patches grow |
| [web-a11y.md](web-a11y.md) | Patches 0077–0078 and parallax-web: the web semantics tree (Flutter's web engine semantics over GPUI's AccessKit tree), the enabler and `set_semantics_mode`, the text scale, the tests |
| [web-a11y-roles.md](web-a11y-roles.md) | Patches 0085–0086 and parallax-web's roles: AccessKit role → DOM, text fields sharing focus with the IME mirror, native views through `aria-owns`, input back to GPUI |
| [web-text-input.md](web-text-input.md) | Patch 0034: the web IME mirror, Flutter's per-field attribute rules, the password element, keyboard layout and IME placement on the caret, the ported test rows, checking in Chromium and Firefox |
| [web-history.md](web-history.md) | Patch 0101: the browser's back button as a back press (Flutter's single-entry browser history), the tests and web-back-check.mjs |
| [web-islands.md](web-islands.md) | Patches 0164–0167: many GPUI windows on one page, `<parallax-island>` (islands.js, the stable page API: load margin, live-window cap), `window_canvas`, sleep out of view and focus tables, islands-check, measurements |
| [web-islands-input.md](web-islands-input.md) | Patches 0205–0206: who has the wheel and a finger's drags over an island (pointer-input), and what each browser allows |
| [web-lifecycle.md](web-lifecycle.md) | Patch 0035: the page lifecycle (focus, visibility, freeze, back/forward cache, unload) as `AppLifecyclePhase`s, the keyboard inset from the visual viewport, tests and web-checks.mjs |
| [haptics.md](haptics.md) | Patch 0018 and Android: `Window::perform_haptic`, the long-press haptic from the behaviour table, each kind per platform (Android, iOS, web), the Android pull, the tests |
| [desktop-touch-behaviour.md](desktop-touch-behaviour.md) | Desktop touch on the macOS, Windows and Linux rows: Flutter's slops per pointer kind, drag devices, physics, touch target, what is not ported, the tests |
| [a11y-core.md](a11y-core.md) | Patches 0074–0076 and `parallax-ext`'s `text_field_a11y`: `aria_live` and `Window::announce`, scroll containers' scroll state and actions, native views (pointer), screen-reader editable text fields, their tests |
| [a11y-native-view-nodes.md](a11y-native-view-nodes.md) | Patch 0076: a native view's placeholder node, grafting the view's own tree, platform stitching (`a11y_native_views`) |
| [a11y-activation.md](a11y-activation.md) | Patches 0094 and 0091: where activation answers with the whole tree (and why not on macOS, Windows, iOS, Linux), grafts after the answer; one heading level rule |
| [text-selection.md](text-selection.md) | Flutter's text selection for Android and touch desktops (`parallax-ext`): the engine, how an app feeds it and draws its overlay, the per-platform rules |
| [text-selection-tests.md](text-selection-tests.md) | Text selection's tests, live checks under Weston, what is not ported, other implementations |
| [os-settings.md](os-settings.md) | Patches 0039–0043 and Android: the OS's reduce-motion and reduce-transparency settings as `App::reduce_motion` / `reduce_transparency`, what each target reads and how it follows changes, the app override, checking it |
| [system-colors.md](system-colors.md) | parallax-platform's live system colours: `observe_system_colors`, `system_color`, `DynamicColor`, the role table per target, each target's reads, change signals and contrast, Android dark mode, the Linux portal check |
| [motion-curves.md](motion-curves.md) | `parallax-motion` curves and tweens: the `Curve` trait (any function, GPUI easing), every Flutter curve, `Lerp` for GPUI's types, `Tween` / `TweenSequence` / `chain`, the ported test tables |
| [motion-hero.md](motion-hero.md) | parallax-motion's shared-element (hero) transitions (Flutter's `Hero` and `HeroController`): tags, the flight lifecycle enum, the offstage measuring frame, the deferred flight layer, gestures, Material's arc paths, what is not ported |
| [motion-navigator.md](motion-navigator.md) | parallax-motion's page stack (Flutter's `Navigator` core): push, pop with results, pop guards, the route lifecycle table, what pages see, accessibility and focus, what is not ported |
| [motion-navigator-back.md](motion-navigator-back.md) | How the navigator hears back per target: back presses, system back swipes, the Cupertino edge drag, back keys, the mouse back button, the platform's back flag |
| [motion-chains.md](motion-chains.md) | parallax-motion chains as data (flutter_animate: rows, `then`, effects, controls, `AnimateList`), Reanimated's entering and exiting presets and modifiers, `Presence` keeping a removed child while it exits, frames and reduce motion |
| [motion-arrive.md](motion-arrive.md) | G19: glass arrives by its optics (a bead swelling from its call point, frosting over as it lands), `Arrive::frame` and `settle` as pure functions of `k`, from the owner's glass shader |
| [motion-presence.md](motion-presence.md) | `Presence`: a removed child keeps painting while its exit chain runs, then leaves (`Exited`) |
| [motion-page-transitions.md](motion-page-transitions.md) | Per-platform page transitions on the navigator: the behaviour-table rows, each ported Flutter transition, the frame functions and paint element, input blocking on moving routes, reduce motion, what is not ported |
| [behaviour.md](behaviour.md) | Target → behaviour table (Flutter's `TargetPlatform` defaults): touch slop, scroll physics, tracker, overscroll, haptics, touch target; extending it |
| [behaviour-tuning.md](behaviour-tuning.md) | How the behaviour row reaches GPUI's gesture tuning automatically, density changes on Android, overriding it, what GPUI reads |
| [ci.md](ci.md) | Every CI job with its tier (six target builds, API checks, Java tests, patch tests, touch, Android smoke, `gate5-*`, essentials per target, plugins, docs), what each checks, adding a target |
| [ci-tiers.md](ci-tiers.md) | Tiered CI: the `changes` job's path and cascade tables (core, essentials, plugins, docs), what always runs everything, device jobs, the four required `tier` checks, plugin rows, the docs check |
| [api-checks.md](api-checks.md) | Public-API snapshots (`api/*.txt`, cargo-public-api) and cargo-semver-checks against the last published versions, the fork's sync verdict (`patch` or `line`), the pinned nightly, running them locally |
| [ci-gate5.md](ci-gate5.md) | Seven `gate5-*` CI jobs run hello and native-view on Linux, Windows, macOS, iOS, the web and Android through `cargo install --path crates/cli` + `cargo parallax` from a clean checkout, app arguments after `--`, and release signing with a throwaway key |
| [motion-idle-check.md](motion-idle-check.md) | The no-idle-frames check: `scripts/motion-idle-check.sh` per target (Wayland commits and the web's rAF callbacks counted outside the app too), its CI steps in the gate5 jobs, measured results |
| [widgets-checks.md](widgets-checks.md) | The per-widget checks: the check table in examples/widgets/a11y/expected.json (steps per input kind, expected nodes), its host run and `scripts/widgets-checks.sh` per target, CI rows, owner checks |
| [looks-checks.md](looks-checks.md) | The look screenshot checks: the Gallery, the `shot` step, goldens on the host (level 2), per-crop parity against reference apps on a target (level 3), the noise floor measured and the proposed thresholds |
| [shot-diff.md](shot-diff.md) | crates/shot-diff: pixelmatch, CIEDE2000 and SSIM ports, Playwright's stable-capture rule and comparator, its command line |
| [refapps.md](refapps.md) | The reference apps (refapps/): our own apps on each OS's toolkit showing the Gallery's rows under its ids; rules, the Compose pilot, measuring GNOME in a container (gtk-ref.sh), never committing OS screenshots |
| [widgets-checks-targets.md](widgets-checks-targets.md) | `scripts/widgets-checks.sh` per target: commands, `--browser`/`--device`/`--port` flags, what each target compares and skips, logs, CI rows |
| [releasing.md](releasing.md) | Cutting a release: patch or line, version bump, CHANGELOG and migration guide, fork crates first, crate publish order, tag and branch, the fresh-install check |
| [ci-local.md](ci-local.md) | Running CI's checks locally: the commands, the Android NDK setup, desktop touch runs |
| [cli.md](cli.md) | cargo-parallax: every command, links to each target's doc |
| [cli-doctor.md](cli-doctor.md) | `cargo parallax doctor`: the table of tools (Rust targets, Android SDK, NDK, JDK, Xcode, Metal, wasm-bindgen, wasm-opt, Linux packages) that `run` and `build` check too |
| [cli-source.md](cli-source.md) | cargo-parallax's source: one `Verb` enum and `COMMANDS` table, shared cargo, template, icon and version modules |
| [cli-toml.md](cli-toml.md) | `parallax.toml`: the `[app]` keys, `[[widgets]]`, `[[controls]]`, assets, links to each target's table |
| [cli-android.md](cli-android.md) | `run android` / `build android`: the `[android]` keys, what run android does step by step, the generated Gradle project, SDK/NDK/JDK requirements |
| [cli-android-release.md](cli-android-release.md) | `build android --release`: the upload key in `[android.release]`, passwords from env or a prompt (never a file), the keytool check, App Bundle vs APK, R8 and the JNI keep rules, error rows, checking a bundle with bundletool |
| [cli-android-release-errors.md](cli-android-release-errors.md) | The errors an Android release build reports and the fix each one names |
| [cli-desktop.md](cli-desktop.md) | cargo-parallax on the desktop: `run`/`build macos` (a real `.app`: Flutter's Info.plist template, `NSIsTouchNative` from `[macos] touch_native`, AppIcon.icns from `app.icon`, universal binaries, ad-hoc signing), `run linux`/`windows` as `cargo run`, the host pick |
| [publishing.md](publishing.md) | `cargo parallax package` (installers) and `publish` (the stores, test tracks first) |
| [publishing-listing.md](publishing-listing.md) | The `store/` folder: texts and screenshots per locale that `publish` writes to the App Store and Google Play |
| [cli-macos-signing.md](cli-macos-signing.md) | cargo-parallax signing the macOS app: ad-hoc or Developer ID (`[macos] signing_identity`, hardened runtime, nested code inside out), `build macos --notarize <keychain profile>` (notarytool, staple, spctl), the dmg, `--dry-run`; names only, never credentials |
| [cli-ios.md](cli-ios.md) | `cargo parallax run ios` / `build ios`: `[ios]` keys (team, min_ios), simulator and device picking, the Xcode project ported from Flutter's Runner template, signing, log streaming, requirements |
| [docs-site.md](docs-site.md) | The docs site: docs-gen turning guide/ into static pages (nav from llms.txt, highlighting, SKILL.md hints), the live demos as islands, running it locally |
| [cli-icon-splash.md](cli-icon-splash.md) | `[app.icon]` and `[app.splash]`: .NET MAUI's MauiIcon and MauiSplashScreen ported (layers, colour, tint, base size), the files each target gets |
| [cli-assets.md](cli-assets.md) | `app.assets`: the app's asset directory copied into each build (iOS bundle, APK `assets/`, web site, macOS Resources, next to the desktop binary), where the app finds it per target, the web server's byte ranges |
| [cli-web.md](cli-web.md) | cargo parallax run/build web: the `[web]` keys, the wasm-bindgen version check, the site it writes, the host page ported from Flutter's template, the built-in server |
| [cli-shot.md](cli-shot.md) | `cargo parallax shot` / `record`: screenshots and frame strips or videos of the running app on Linux, taken from outside through a private headless Weston; the `[shot]` keys, what is left per target |
| [android.md](android.md) | The Android backend: Activity → JNI → Platform, Looper dispatcher, surface state machine, renderer table, the parts each subsystem doc details |
| [android-entry-point.md](android-entry-point.md) | The Android app entry point: launch, open_window and android_main!, the public Error, running on the emulator |
| [android-stubs.md](android-stubs.md) | What GPUI asks of a platform that Android does not do yet, and what happens instead |
| [android-touch.md](android-touch.md) | Android touch: ported AndroidTouchProcessor → JNI pointer packet → Rust decoder → TouchEvent per device route, what is not yet wired, following Flutter packet changes |
| [android-a11y.md](android-a11y.md) | Android accessibility: AccessKit's ported adapter behind the view's node provider, hover routing under TalkBack, the window state machine, the native-view seam, text scale |
| [android-a11y-checks.md](android-a11y-checks.md) | Checking Android accessibility: the TalkBack AVD, uiautomator dumps against tables (hello, the native-view graft), explore-and-activate, why not in CI |
| [android-a11y-oracle.md](android-a11y-oracle.md) | Flutter's `AccessibilityBridgeTest` rows on the ported adapter, which differ by design, and the gaps filled from Flutter |
| [android-mouse.md](android-mouse.md) | Android mouse, trackpad and wheel: device-kind routes, mouse action and button tables, click counting, scroll signs |
| [android-smoke.md](android-smoke.md) | android-smoke.sh: hello on an emulator, the step table (tap, type, rotate, background) |
| [android-smoke-ci.md](android-smoke-ci.md) | android-smoke.sh: finding tap targets by colour, the CI job, limits |
| [examples.md](examples.md) | The hello example: what it shows, its entry point per target |
| [site.md](site.md) | The website: the homepage (HTML and CSS, the owner's design's canvas hero and motion in plain JS) and the local-only Meet the looks page, how to run and deploy it |
| [site-islands.md](site-islands.md) | Live Parallax canvases in the site's pages: islands.js, the `data-look` theme, the homepage's islands, how to add one |
| [examples-a11y.md](examples-a11y.md) | hello's accessibility screen: its node ids, the expected-tree and action tables every adapter checks against (`a11y/expected.json`), and the host test |
| [examples-native-view.md](examples-native-view.md) | The `native-view` example, one crate for every target: the shared GPUI side, the `make_view` rows per target (Wayland, Windows and WebView2, Apple, Android, web), its options, its log lines and the regexes the checks read them with |
| [examples-motion.md](examples-motion.md) | The `motion` example: a screen per motion feature on GPUI's own animation element and spring, the `// lane:` spots parallax-motion takes over, the idle meter (a root canvas frame counter) and its log lines |
| [examples-widgets.md](examples-widgets.md) | The `widgets` example: a screen per widget group on parallax-widgets, the theme switch, stable node ids, the `// batch 2:` spots and stand-ins, adding a screen |
| [examples-demo.md](examples-demo.md) | The `demo` example, Paraphrase: a fake X-style app using nearly every Parallax feature; its modules, the shell per window width, how screens, routes and data extend |
| [examples-demo-frame-rate.md](examples-demo-frame-rate.md) | Paraphrase's frame rate: why Home's feed is a `VirtualList`, and `--autoscroll` to measure frames |
| [examples-demo-media.md](examples-demo-media.md) | Paraphrase's pictures and video: the generator tool, renditions per drawn width, BlurHash placeholders, HDR, the HLS ladder |
| [examples-run.md](examples-run.md) | Running hello on desktop, web, Android and iOS (CI build only) |
| [android-tests.md](android-tests.md) | JVM tests of the ported Android Java: Robolectric project, native shadow, Parallax's own tests |
| [android-tests-porting.md](android-tests-porting.md) | The JVM test stack's versions, porting the next Flutter test, the tests ported so far |
| [android-predictive-back.md](android-predictive-back.md) | Android 13+ back: the ported back callback registered while the app handles back (patch 0100), predictive back progress → back gestures, checking it on an emulator |
| [android-keys.md](android-keys.md) | Android keys: ported KeyboardManager, key-data decoder and KEYS table, back → BackGestureEvent |
| [android-back-key.md](android-back-key.md) | Android's back key and button: who claims back, `set_framework_handles_back`, what happens when nothing claims it |
| [native-view-android.md](native-view-android.md) | `NativeView` on Android: a `SurfaceControl` under GPUI's buffer or a `View` under its translucent surface, placement per frame, focus and Back, touch forwarding, the example |
| [native-view-android-hosting.md](native-view-android-hosting.md) | How each kind of Android native view is hosted (View, SurfaceControl, `in_surface`), stacking, clip, the growing edge, GL vs Vulkan |
| [native-view-android-checks.md](native-view-android-checks.md) | `scripts/android-native-view-checks.sh`: the Android native view emulator checks (per-frame view, div and gap colours, frames/s, stacking, Back) and their results |
| [native-view-apple.md](native-view-apple.md) | Patches 0059–0064: `NativeView` on macOS (upstream) and iOS: where the view goes, who takes input over it, presenting in step, the alpha log, the example on Apple targets |
| [native-view-ios.md](native-view-ios.md) | Native views on iOS only: shared touches, rotation, the keyboard |
| [native-view-apple-checks.md](native-view-apple-checks.md) | The iOS simulator checks for patches 0059–0064 (`apple-native-view-checks.sh`) and the per-frame recording counter (`apple-native-view-frames.py`): view, div and gap colours in every frame, input, keyboard after a dropped view |
| [ios-keyboard.md](ios-keyboard.md) | Patches 0031–0033: iOS hardware keyboard presses → GPUI key events (Flutter's key responder, GPUI first then UIKit's text system), the keyboard inset's docked-frame maths and animation, layout-change notifications, the host tables and simulator checks |
| [android-fonts.md](android-fonts.md) | Android system fonts: fonts.xml parser, fallback table, runtime locale changes, the FontSystem from patch 0002 |
| [ios-text-selection.md](ios-text-selection.md) | Patch 0038: UIKit's own selection UI on iOS (`UITextInteraction`): what each gesture does, how the text input view covers GPUI's view and claims only touches on the text, geometry from the input handler, checks, what is not done |
| [ios-text-input.md](ios-text-input.md) | Patches 0028–0030, 0036, 0037: Flutter's `FlutterTextInputPluginTest.mm` cases as a table against gpui_platform_ios's `UITextInput` view on the simulator (ios-text-oracle.sh), the failures and Flutter's fixes (edit actions, content type), cases left out, the size limit |
| [ios-a11y.md](ios-a11y.md) | parallax-ios: AccessKit's iOS adapter ported to objc2 0.6 (`accesskit_ios` 0.3.0, AccessKit 0.25), fixes from `main` ported in (#782, #815, #839, #862, #873), its two adapters, running its tests on the simulator |
| [ios-a11y-wiring.md](ios-a11y-wiring.md) | Patch 0082: gpui_platform_ios's accessibility host and GPUI's view's forwards, the facade installing parallax-ios, and what parallax-ios adds (text fields, native views, show on screen) |
| [ios-a11y-oracle.md](ios-a11y-oracle.md) | Flutter's `SemanticsObjectTest` and `accessibility_bridge_test` as 35 rows on the simulator, the four decided differences, what is not ported |
| [ios-a11y-checks.md](ios-a11y-checks.md) | hello's VoiceOver elements through idb against expected.json (ios-a11y-checks.sh, CI), Dynamic Type (patch 0083), the owner's VoiceOver check |
| [android-text-input.md](android-text-input.md) | Android text input: ported TextInputPlugin/InputConnectionAdaptor, the Java↔GPUI sync protocol, configuration tables, limits |
| [android-dialogs.md](android-dialogs.md) | Android `prompt`, `open_url` and file prompts: the ported DialogModule, UrlLauncher and FilePicker, the alert button table, cache copies and save write-back, emulator results |
| [android-clipboard.md](android-clipboard.md) | Android clipboard: GPUI's clipboard calls → the ported PlatformPlugin clipboard methods over JNI, plain text only |
| [android-autofill.md](android-autofill.md) | Android autofill: GPUI's hint → Flutter's `Configuration.Autofill`, the field id, AutofillManager calls, filled values through the merge path, the hint table |
| [android-emoji.md](android-emoji.md) | Android colour emoji: fonts.xml emoji faces drawn by Android over JNI, one glyph per cluster, metrics, emoji-picker cost |
| [android-lifecycle.md](android-lifecycle.md) | Android lifecycle: Activity callbacks → state machine → upstream lifecycle, memory and window hooks; onDestroy choice; several live Activities |
| [android-surface.md](android-surface.md) | Android surface: the surface state machine and device-loss recovery |
| [android-multi-window.md](android-multi-window.md) | Android multi-window: one GPUI window per Activity, routing by Activity id, `launch` once per process and `open_window` per Activity, an app-closed window finishing its Activity at once |
| [android-multi-window-check.md](android-multi-window-check.md) | Checking Android multi-window on an emulator: split screen, rotation, Back |
| [known-gaps.md](known-gaps.md) | What the finished phases left open on purpose: deferred pointer, Android, desktop and web work, upstream behaviour kept, hardware-bound checks |
| [known-gaps-windows.md](known-gaps-windows.md) | What the first Windows pass by hand (a VM without a GPU) left open or unchecked: real hardware, notifications without an app identity, the print dialog's log noise, ZoomView's spill |
| [known-flaky.md](known-flaky.md) | CI jobs that failed on runner, emulator or timing trouble, with runs and follow-ups; known product issues a check row found |
| [traces-desktop.md](traces-desktop.md) | Desktop trace fixtures: the folders the replay reads, what a Windows, Wayland, X11 or macOS harness must write, the device column, the Weston headless harness for Wayland and X11, checking a harness |
| [traces.md](traces.md) | Touch traces: hello's trace pad recorder, record-traces.sh on the Android emulator, headless Chromium (CDP) and the iOS simulator (idb), the replay test and its tolerance |
| [scroll-physics.md](scroll-physics.md) | Patch 0012: GPUI's one `ScrollPhysics` (Flutter's bouncing and clamping physics) for flings, overscroll and the table, Flutter's physics module on GPUI's springs, what is not ported yet, the ported test tables |
| [overscroll-lists.md](overscroll-lists.md) | Patch 0212: how list and uniform_list overscroll, and which of nested scroll views moves with a pan |
| [widgets-adaptive.md](widgets-adaptive.md) | `SizeClass` (compact, medium, expanded from any width; `SizeClassLayout`) and adaptive overlays: the (size class × opening device) → popover, sheet or native table for `Select`, `Combobox`, `DropdownMenu` and the generic select, combobox and menu, the native presenter hook |
| [widgets-select.md](widgets-select.md) | parallax-widgets' `Select` and `Combobox`: the list's decisions (transition, filter, groups, React Aria's text rules), keys, pointer and touch, size and placement, screen-reader tree, parts, states and motion |
| [widgets-text-field.md](widgets-text-field.md) | parallax-widgets' `TextField` and its multi-line mode: builder, editing states, secure input, helper and error text, offsets and formatting, parts, states and motion, theme tokens, tests |
| [widgets-text-field-scrolling.md](widgets-text-field-scrolling.md) | how a text field keeps its caret in view: its own scroll view, touch drags, scrolling into view above the on-screen keyboard (patch 0111) |
| [widgets-text-keys.md](widgets-text-keys.md) | The text field's per-OS key table (Flutter's shortcuts by host family, the Cocoa keys), what the browser keeps, the undo history |
| [motion-implicit.md](motion-implicit.md) | parallax-motion's implicit values (Flutter's implicit animations): `window.animated(key, target, transition, cx)` and `Implicit<T>`, each Flutter widget as a field, `Phase::Ended` as `onEnd`, the ported tests |
| [motion-layout-transitions.md](motion-layout-transitions.md) | `.layout(id, transition)` (Reanimated's layout transition presets on patch 0096's bounds, offset in prepaint, why size is not interpolated) and `.animate_size(id, transition)` (Flutter's `AnimatedSize`) |
| [motion-layout-siblings.md](motion-layout-siblings.md) | `.animated_layout(scope, transition)` on any parent (keyed or positional children), `List::animated_layout`, `AppBar::flexible_title` (Flutter's `FlexibleSpaceBar` title collapse), reduce motion |
| [widgets-button.md](widgets-button.md) | `Button`: variants, sizes, touch target, toggled and loading, hover that ignores taps, parts, states, motion, parity |
| [widgets-spin-split.md](widgets-spin-split.md) | `SpinButton` (GtkSpinButton: React Aria's number field stepping, wrap, digits, typed entry, spin button node) and `SplitButton` (AdwSplitButton: main action plus menu arrow) |
| [widgets-button-group.md](widgets-button-group.md) | `ButtonGroup` (Material 3 Expressive: standard groups whose pressed item grows into its neighbours, connected groups with position corners, single or multiple toggles, React Aria's toolbar and radio group keys) |
| [widgets-floating-toolbar.md](widgets-floating-toolbar.md) | `FloatingToolbar` (Material 3 Expressive: a pill of buttons, a FAB beside it that it collapses into, `Expansion`, toolbar keys) |
| [widgets-theme.md](widgets-theme.md) | The widget theme as data: token groups (colour roles, type ramp, sizes and the touch target, radius, shadow, motion, material, the theme sheet), the neutral preset, reduce motion, adding a token |
| [widgets-type-and-material.md](widgets-type-and-material.md) | The type ramp (`TextTokens`: roles, who reads them, the OS text scale) and the material roles (`MaterialTokens`: which widget paints which surface) |
| [widgets-typography.md](widgets-typography.md) | Semantic text: `Heading::display` / `h1..h3`, `Text::body` / `muted` / `caption` / `mono`, `Prose` (65ch measure); roles, colours, text scale, tabular numerals, wrapping, the monospaced family |
| [inspector.md](inspector.md) | The in-app layout inspector (debug builds): Ctrl/Cmd+Shift+I (Alt+Shift+I on the web), GPUI's inspector picking, padding / gap / baseline paint, tap target, contrast, overflow and pixel-grid flags, the shared blueprint painters |
| [inspector-style-edit.md](inspector-style-edit.md) | The inspector's live style editor: spin buttons, colour pickers and choices over the pinned `Div`'s style through GPUI's `DivInspectorState` hook, Reset, Copy as code, limits |
| [hot-reload.md](hot-reload.md) | Hot reload on desktop: the facade's `hot-reload` feature (upstream GPUI's subsecond hot patching), running under `dx serve --hot-patch`, what can and can't be patched |
| [widgets-layout.md](widgets-layout.md) | Container-owned spacing: `VStack` / `HStack` / `Cluster` (Braid Stack / Inline, Flutter `Wrap`), `fill` and the Taffy min-size trap, `Section` gaps as data, `Spacer`, the one-device-pixel `Divider`, `Split` (gpui-kit `Resizable`), `.animated_layout` on stacks |
| [widgets-grid.md](widgets-grid.md) | `AutoGrid::min_col`: as many equal columns as the grid's own width holds (CSS `repeat(auto-fit, minmax(min, 1fr))`, css-grid-1 §7.2.3.2), the `grid_gap` token |
| [widgets-fluid.md](widgets-fluid.md) | Fluid controls: each generic widget hugs or fills (`Width`, `.max_w`, derived minimums), `flex_none` on hugging controls, ellipsis on long labels, the label-only generic `Button`, one first baseline (Capsize trim, `Text::cap_trimmed`), why not Taffy baseline alignment |
| [widgets-form.md](widgets-form.md) | `Form` / `FormRow`: labels in a measured, capped column beside the controls or above them by the form's own size class (gpui-kit Form, SwiftUI `LabeledContent`), label centred on the control's first row, React Spectrum's help/error rule, label and message as `labelled_by` / `described_by` relations, `FormControl` |
| [widgets-space.md](widgets-space.md) | Spacing tokens: `Space::{Inline … Page}` (T over powers of φ on the u grid), density from the behaviour row (Flutter's `VisualDensity`), proximity by construction, overriding |
| [widgets-scaffold.md](widgets-scaffold.md) | The page shell: ground and base text, slots (app bar, body, bottom bar, drawer), safe-area and keyboard insets, tap outside to blur, the drawer's edge swipe (Flutter `DrawerController`), the desktop title bar (gpui-kit `TitleBar`), `ScaffoldTokens` |
| [widgets-scaffold-chrome.md](widgets-scaffold-chrome.md) | The Scaffold's desktop title bar, GNOME header-bar look and client-side window frame |
| [widgets-navigation-shell.md](widgets-navigation-shell.md) | `NavigationShell`: one destination list shown as a bottom tab bar, a rail or a permanent sidebar by size class (Flutter `AdaptiveScaffold`), on a fixed-body Scaffold, value in / closure out |
| [widgets-surface.md](widgets-surface.md) | Surface depth: `SurfaceTier` passed down by value, `Theme::colors_on` / `material_on`, Material 3's surface-container tone steps, muted text held at 4.5:1 |
| [widgets-styling.md](widgets-styling.md) | The styling and motion contract every widget follows: root `Styled`, `<Widget>Part` × `State` styles (`StyleSheet`), the theme sheet (`theme.styles`), `<Widget>Motion` overrides, slots, layering order, how to write a widget to it |
| [widgets-parts.md](widgets-parts.md) | Shared parts a look can add (ink, press morph, thumb, track, floating label, ring, arrow, pill, `Stroke`, `SideBorders`): tokens in `Theme::parts`, part names, which are wired |
| [widgets-calendar.md](widgets-calendar.md) | `Calendar`: values, bounds and matchers, the WAI-ARIA grid keys, screen-reader grid with full-date names, parts and page motion, the day slot, parity |
| [widgets-date-picker.md](widgets-date-picker.md) | `DatePicker`: committed value vs the calendar's draft, date and time (granularity), popover or bottom sheet by a table, clear, presets, typed entry, bounds, screen readers, parts and motion, parity |
| [widgets-time-field.md](widgets-time-field.md) | `TimeField` and `DateField`: segmented entry, the key table (React Aria's page/home/end), spin button segments, touch keyboard, parts, parity |
| [widgets-time-dial.md](widgets-time-dial.md) | `TimeDial` (Flutter's M3 time picker dial: tap and drag maths, 24-hour inner ring, five-minute tap rounding, hour then minutes, toggles and AM/PM, keys, slider node), parts, parity |
| [widgets-overlays.md](widgets-overlays.md) | The widget overlay layer: `Root` and its plugins, `Popup`, `Positioner` placement, focus traps, the open-popup registry, `Popover` (keyboard, touch, screen reader, motion) |
| [widgets-elastic-overlays.md](widgets-elastic-overlays.md) | The generic overlay widgets (popover, menu, dialog, tabs, tab bar, app bars, drawer, toolbar): one tween/presence/travel core, pieces and tones, geometry tables |
| [widgets-toggles.md](widgets-toggles.md) | `Switch` (thumb drag), `Checkbox` (mixed), `Radio` and `RadioGroup` (group value): WAI-ARIA keys, pointer and touch, screen reader nodes, sizes, label side and RTL, parts, states, motion, parity |
| [widgets-slider.md](widgets-slider.md) | `Slider` (single and range, horizontal and vertical, steps, value mappings): keys, pointer and touch, coincident thumbs, events, screen reader values and names, parts, states, motion, parity |
| [widgets-color-picker.md](widgets-color-picker.md) | `ColorPicker`: saturation × brightness area, hue and alpha sliders, hex field, swatches; React Aria's area keys and value text, pointer and touch, screen-reader nodes, parts, states, motion, theme tokens, parity |
| [widgets-navigation.md](widgets-navigation.md) | `AppBar` (large title collapsing on scroll, back button on a navigator, scroll behaviours), `TabBar` and rail, `TabStacks` (a navigator per tab, re-select pops to root), safe areas, parity |
| [widgets-wide-rail.md](widgets-wide-rail.md) | `TabBarLayout::WideRail`: Material 3 Expressive's wide navigation rail on the tab bar (collapsed and expanded widths, labels beside icons, header, width animation), parity |
| [widgets-navigation-drawer.md](widgets-navigation-drawer.md) | `NavigationDrawer` (Material 3's drawer content: destinations, headlines, dividers, the selected pill, vertical tab keys, navigation landmark), shown modally in a start-edge `Dialog` sheet, parity |
| [widgets-search-bar.md](widgets-search-bar.md) | `SearchBar` (Material 3's search bar: pill around the app's `TextField`, drawn magnifier, trailing slots, submit, search box role), parity; no suggestions view yet |
| [widgets-tabs.md](widgets-tabs.md) | `Tabs` (tab list and panels, APG keys, automatic or manual activation, sliding indicator, scrolling row) and `SegmentedControl` (radio group, sliding and dragged thumb), parity |
| [widgets-a11y-props.md](widgets-a11y-props.md) | Which accessibility property each widget sets (popup, autocomplete, invalid, required, busy, modal, hidden, controls, active descendant), the roles the widgets use |
| [widgets-a11y-platforms.md](widgets-a11y-platforms.md) | What every platform's screen reader gets from each widget property, and what it cannot express |
| [widgets-a11y-actions.md](widgets-a11y-actions.md) | Screen-reader custom actions (`aria_custom_action`, patch 0120): what each platform's reader gets and how to invoke them |
| [widgets-tooltip.md](widgets-tooltip.md) | `Tooltip`: hover and keyboard-focus delay, grace switching, long press on touch, Escape, described-by, the window's tooltip layer |
| [widgets-menu.md](widgets-menu.md) | `DropdownMenu` and `ContextMenu`: items as data (check, radio, separator, label, submenu, shortcut hint), WAI-ARIA menu keys, type-ahead, RTL, screen-reader roles |
| [widgets-menu-preview.md](widgets-menu-preview.md) | `ContextMenu`'s lifted preview on a long press (iOS Haptic Touch): `PreviewOn`, `.preview`, `MenuPreviewTokens`, blur and dim, menu placement (Flutter's `CupertinoContextMenu`) |
| [widgets-dialog.md](widgets-dialog.md) | `Modals`, `Dialog`: modal and alert dialogs and sheets, focus in/trapped/returned, close reasons, platform back, the scrolling body, sizes, safe area and keyboard, parts and motion |
| [widgets-sheet.md](widgets-sheet.md) | Bottom sheets: detents (fraction, height, fit content), Flutter's drag, snap and scroll hand-off, undimmed detents, keyboard modes, the adjustable grabber, parity with UIKit and gorhom |
| [widgets-glass.md](widgets-glass.md) | Glass behaviours a look turns on (`GlassTokens`): glow from the press point, `GlassGroup` merging, morph out of the trigger, a sheet's material per detent, the scroll edge's blur mask, the indicator's stretch by velocity |
| [widgets-lists.md](widgets-lists.md) | `List`, `ListSection`, `ListRow` (plain, grouped, inset-grouped; slots, accessories, separators), swipe actions (touch arena, full swipe, context menu), `VirtualList` (sections, sticky headers, selection, listbox keys) |
| [widgets-scroll-view.md](widgets-scroll-view.md) | `ScrollView`: keyboard scrolling, pull to refresh (`RefreshState`, Material and Cupertino rules per target), the screen reader's Refresh button |
| [widgets-scrollbar.md](widgets-scrollbar.md) | `Scrollbar`: track and thumb from gpui-kit, show mode by pointer type, on scroll views, lists, menus and text areas |
| [widgets-card-avatar.md](widgets-card-avatar.md) | `Card` (slots, pressable as one button) and `Avatar` / `AvatarGroup` (image, initials, status, "+N") |
| [widgets-toast.md](widgets-toast.md) | `Toasts` and `Toast`: queue, stack or spread out, update by id, promise, pauses, swipe (Flutter's `Dismissible`), placement with insets, F6 and Escape, live regions |
| [widgets-feedback.md](widgets-feedback.md) | `ProgressBar`, `LevelBar`, `Spinner` (circular, spokes and morph), `Skeleton`, `Badge`, `Banner`: behaviour, screen readers, endless animations without idle frames, parts and motion, parity |
| [widgets-loading.md](widgets-loading.md) | The spinner's morph look and contained variant: androidx's graphics-shapes (rounded polygons, morphs) and Material 3 Expressive's loading indicator timing, size and colours |
| [widgets-expander-carousel.md](widgets-expander-carousel.md) | `Expander` (AdwExpanderRow: disclosure table, enable switch, slide-down reveal) and `Carousel` with `CarouselDots` (AdwCarousel: paged swipe with snap, keys, dots) |
| [widgets-zoom.md](widgets-zoom.md) | `ZoomView` (Flutter's InteractiveViewer): pinch, double tap, Ctrl/Cmd + wheel, pan while zoomed, inertia, rubber band; `ZoomTuning`; living inside a scroll view or carousel |
| [motion-values.md](motion-values.md) | `Motion<T>` (retargets, keeps velocity) and its drivers (timed, Reanimated spring and decay, gesture release, simulations, the app's own), Flutter's `AnimationController` and `CurvedAnimation`, ticking only while moving, `Oklab` colours, the wall-clock rule after a pause |
| [motion-reduce.md](motion-reduce.md) | Reduce motion: `ReduceMotion` against the OS setting, the `MotionKind` → `Reduced` table (jump or faster) per kind of animation |

---
*Last updated: 2026-12-11 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
