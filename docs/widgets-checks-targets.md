# Widget checks per target

How [widgets-checks.sh](../scripts/widgets-checks.sh) runs the check table ([widgets-checks.md](widgets-checks.md))
on each target, what it compares and what it skips.

```sh
scripts/widgets-checks.sh wayland | x11          # Weston headless, Weston's test plugin, AT-SPI (as a11y-checks.sh)
scripts/widgets-checks.sh windows                # touch-inject, UI Automation
scripts/widgets-checks.sh android                # adb input (touchscreen, keyevent, text), uiautomator
scripts/widgets-checks.sh ios                    # macOS: idb (tap, key, text), idb describe-all
scripts/widgets-checks.sh macos                  # a GUI session: CGEvents, the AX API (a11y-ax.swift)
scripts/widgets-checks.sh web                    # Playwright (widgets-web.mjs) in Chromium, the semantics DOM
scripts/widgets-checks.sh --browser firefox web popover   # Firefox, only rows whose widget/input/name has "popover"
scripts/widgets-checks.sh --device emulator-5556 android   # that device (an iOS simulator's name or udid for ios)
scripts/widgets-checks.sh --port 8800 web        # web on 8800, Chromium's debugging port 8801
```

Flags come before the target, check filters after it. `--browser` is `chromium` (default), `firefox` or
`firefox-touch`; `--device` defaults to ANDROID_SERIAL or the only device, or the first iPhone simulator; `--port
<base>` moves the local ports so parallel runs don't collide: the web server on `<base>` and Chromium's debugging port
on `<base>+1` (default 8790 and 9240), iOS's idb companion on `<base>` (default 10883). `--app system` runs
parallax-system's example and table instead of the widgets demo ([system-checks.md](system-checks.md)).
`--ci` (CI's steps that need it) skips the rows `CI_ROWS` in widgets_checks.py names, each with the failing run's
evidence: a check the CI device cannot reach (the iPad menu bar), still run on an owner's simulator.

Each screen's node rows, then each check row, run on a fresh app (on the web a release build, reloaded per row from
the browser's cache: the server answers an unchanged file `304`, [cli-web.md](cli-web.md)), its tab opened, then a
pause of `OPENED_SECONDS` (1 s; none on the web, whose click and tap return once the page drew the frame after them,
Playwright's auto-wait); a result is polled for up to 10 s, a pointer step waits for its node to stand still (two equal
reads, Playwright's "stable" check, [ledger](../third_party/playwright/PORTED.md); `widgets_checks.py --test`) for up
to `FIND_SECONDS` (10 s; 30 s on Android and iOS, whose reads take seconds), and a tool
call that hangs fails its row after 120 s. An idb call whose error says "retry the read" (the simulator's
accessibility service missed its 10 s timeout, or SpringBoard just restarted) runs once more. The checks never scroll, so each target shows every screen whole: Weston's
output is 400 × 1200 px, the Windows demo's client area 420 × 1000 on a 1920 × 1080 display (touch-inject
`place`, `display`), Android's display 1080 × 4200, and CI runs iOS on the tallest iPad simulator. Compared per
target: presence, role (`ROLES`), name, a text field's value (a slider's value text on the web), a toggle's state, non-empty bounds, and focus where
the API reports it (AT-SPI, UIA, uiautomator; a list's active row inside it counts, as AccessKit gives it the platform focus). The web reads values as a screen reader does (an
input's value, a range's `aria-valuetext`, a combo box's content); for a role ARIA gives no value it names the node by
its label and value, as Flutter's web engine ("Upload 0"), and writes a group with no shown
children as text with no role (iOS as static text); `NAME_WITH_VALUE` and `LEAF_GROUP_AS_TEXT` in widgets_checks.py accept those. A row a target cannot drive prints `skip` with why: Android and iOS
have no screen-reader steps (TalkBack and VoiceOver are run by ear), Playwright's Firefox page has a mouse or a touchscreen, not
both (with touch on, its mouse reaches no pointer listener), so `firefox` runs the mouse rows and `firefox-touch`
the touch rows; idb sends no chords (`shift-tab`), iOS has no mouse, and Android's `input mouse` sends no button (Flutter's processor reads it as a trackpad pan,
[android-mouse.md](android-mouse.md)), so Android's mouse is left to parallax-android's host tests. Android finds nodes by resource id, which
parallax-android sets to the author id (Flutter's `setViewIdResourceName(identifier)`); a node's content description
is its name and its text its value. A field's or spin button's label is its hint, which uiautomator does not dump:
its name is not compared there (TalkBack reads it: an owner check); idb stops at a labelled group, so every node its
dump leaves out is taken from idb's `--api axbridge` view tree and read with `describe-point` at its centre (or just
inside a corner); one no point reaches is a container, read from the tree as a group (a dialog on iOS), or a
childless leaf a same-frame sibling covers (the colour area's sliders), typed from its traits. `KNOWN_GAPS`
skips rows that need a node an adapter does not show yet ([known-gaps.md](known-gaps.md)); iOS has no mixed toggle value, so a mixed check box reads as checked there, as on Android. Every target's SetValue types text, so a slider's numeric SetValue row is the host's only. Logs and failed dumps:
`target/widgets-checks/<target>/` (`web-<browser>/`). Needs: as [a11y-checks.md](a11y-checks.md) (Linux, Windows),
[ios-a11y-checks.md](ios-a11y-checks.md) (idb), [web-text-input.md](web-text-input.md) (Playwright), and
cargo-parallax on PATH.

**Wayland and X11 on a desktop**: run the whole script inside a container (Weston's build dependencies, Xwayland,
at-spi2-core, python3-pyatspi; the checkout at its own path, its `target/` on a volume of its own), never with
`WESTON_RUN` alone: the container's own network namespace keeps Xwayland's abstract X socket apart from the
desktop's, so the demo can never open on a display of the desktop session. The container needs a `/tmp/.X11-unix`.

**macOS** (backend `ax`) reads [a11y-ax.swift](../scripts/a11y-ax.swift)'s `nodes` (AXIdentifier is the row's id)
and drives with CGEvents (`click`, `key`, kVK codes in `KEYS`' `mac` column); it needs a logged-in GUI session whose
terminal has Accessibility access, which ssh and CI lack (as [a11y-checks.md](a11y-checks.md)), so it is an owner run.
Its `ROLES` column comes from accesskit_macos and is unverified until that run.

CI ([ci-tiers.md](ci-tiers.md), essentials tier): `essentials-linux` runs `wayland` and `x11`, `essentials-windows` runs
`windows`, `essentials-web-chromium` runs `web --browser chromium` and `essentials-web-firefox`, in parallel, `firefox` then `firefox-touch`
(one artifact per job), `essentials-ios` runs
`ios` (the motion demo too) on the tallest iPad simulator, booted first and used once it launches an app,
`essentials-android` runs `android`.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
