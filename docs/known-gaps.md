# Known gaps

What is open on purpose: deferred work, upstream behaviour
Parallax keeps, and checks that need hardware. Fix one, then delete its line in the same change. Checks the owner
runs by hand are listed in `drafts/owner-checks.md` (git-ignored), not here.

## Pointer and touch

- Web pens read as `Mouse`: `gpui_platform_web` sends pens down the mouse path; a fix needs a device field on mouse events
  (~95 struct literals across backends, [core-patches.md](core-patches.md)).
- `PointerDevice` still defaults to `Touch` (`#[default]`, patch 0003); dropping it needs `TouchEvent` without `Default`.
- Chorded mouse: a div's `on_click` fires on the first mouse-up after a Left down, whichever button (upstream desktop
  behaviour, [upstream-notes.md](upstream-notes.md)).
- Overscroll covers `div` scroll containers only; `uniform_list` and `list` stop hard (their visible range assumes an
  in-range offset, [overscroll.md](overscroll.md)).
- Touches are recognized per window: a fling over another list than the one still moving stops that one and, on iOS,
  adds its speed ([scroll-physics.md](scroll-physics.md)).
- iOS flings repeated quickly build up less speed than UIKit's: ten in four seconds covered 232 rows of 56 pt where a
  `UIScrollView` covered 868 (iPhone simulator, iOS 27.2, 2026-12-12). Flutter's rule drops the carried speed when the
  next fling is under half of it. Needs measuring against UIKit.
- Momentum's stop tolerance uses a fixed device pixel ratio of 2; `tolerance_for` already takes the window's scale.
- Flutter's trackpad pan/zoom cases of `scale_test.dart` and its multi-pointer drag cases are not in the tables.
- Behaviour-table values GPUI doesn't read yet: pan and scale slops (GPUI derives them from the touch slop),
  `dragStartDistanceMotionThreshold`, touch-target minimum ([behaviour-tuning.md](behaviour-tuning.md)).
- `parallax-ext` extension traits such as `.hit_slop()` wait for real friction in app code.

## Android

- Autofill: no save prompt (GPUI has no finish-autofill-context API), no field groups (GPUI announces only the focused
  field), and a suggestion on screen doesn't follow a moved field (Flutter behaves the same)
  ([android-autofill.md](android-autofill.md)).
- Mouse: no hover enter/exit (Flutter's processor ignores `ACTION_HOVER_ENTER/EXIT`), a second button during a drag
  sends no down or up, and `set_cursor_style` sets no pointer icon ([android-mouse.md](android-mouse.md)).
- Emoji picker stall on API 28: 100 new emoji cost a median 92 ms once; the off-thread design is in
  [android-emoji.md](android-emoji.md#cost), built only if a real device shows it matters.
- Emulator GL renders RGB 565 (wgpu-hal `choose_config` without sRGB), so dark colours band on emulators only.
- Rust unit tests still missing for the key-code table, surface state machine, editing-state bridge and fonts.xml parser.
- With the soft keyboard up inside a sheet, the main thread stalls 20 to 25 s on an emulator without a GPU (CI's); fine
  with one. Why is open ([known-flaky.md](known-flaky.md)).

## Desktop and web

- X11 has no native views: `NativeView::new` fails there (no underlay, [native-view.md](native-view.md)).
- No CI check that text actually draws on desktop (an ink check on a window capture); nothing caught 0.1.1–0.1.4
  shipping macOS with no text.
- hello on the web draws no CJK: no CJK font is embedded, and `gpui_platform` builds `WebPlatform` with emoji-only
  canvas fallback.
- Patch 0010's `discardMarkedText` on macOS is unchecked with a real Japanese IME.

## Live images

[live-images.md](live-images.md), patch 0214.

- Metal and Direct3D 11 draw no live image yet, and glass over a native view there keeps its fallback colour.
- Android has no zero-copy form: frames from a decoder are copied to memory first.
- A dmabuf is imported anew each frame, and there is no fence: hand over a frame once its pixels are written. Run on
  NVIDIA only; AMD and Intel are unchecked. A compressed layout (more than one plane a texture) is refused.
- A picture shown at under a quarter of its size shimmers: four samples a pixel, no mips.

## OS looks

- No look has passed its screenshot comparison in full; each look's doc lists its measured gaps ([looks.md](looks.md)).
  Windows 11 against WinUI 3 was never measured.

## Hardware

- No touchscreen laptop: desktop traces are injected ([traces-desktop.md](traces-desktop.md)); pens are recorded on
  Windows only, not X11, Wayland or the web.
- No real phones: releases are emulator- and simulator-verified. Gate 1's keyboard runs used `google_apis` images;
  Play images (Gboard as users get it) for API 28, 33 and 35 are still to install.

## Not run by hand yet (0.9.0)

- Inlays and native islands on real phones, and on a Windows PC: CI compiles them there and runs their tests.
- Passkeys against a real website's server, in the OS's own sheets. On Apple they also need the associated-domains
  entitlement, which `cargo parallax` doesn't sign in yet ([passkeys.md](passkeys.md)).
- Android's inlays below API 35, and a Google map with a key.

---
*Last updated: 2026-12-14 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
