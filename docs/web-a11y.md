# Web accessibility: the semantics tree

Screen readers cannot read GPUI's canvas, so on the web [parallax-web](../crates/web/) keeps a hidden ARIA DOM over it,
built from GPUI's AccessKit tree: Flutter's web engine semantics (`lib/web_ui/lib/src/engine/semantics/`), ported
([PORTED.md](../third_party/flutter/PORTED.md)). Owner decisions: [AGENTS.md](../AGENTS.md), Accessibility.

## How it fits

- **Hook** ([patch 0077](../patches/0077-web-a11y-host.patch)): gpui_platform_web hands each window's `a11y_init`,
  `a11y_tree_update` and `a11y_update_window_bounds` to an `A11yHost`; the core builds the tree on wasm too.
  [parallax-platform](../crates/platform/src/lib.rs)'s `web_platform` installs parallax-web's host;
  `parallax::run` keeps the switch as a GPUI global.
- **Host** ([host.rs](../crates/web/src/semantics/host.rs)): one phase per window, decided by one table
  ([mode.rs](../crates/web/src/semantics/mode.rs): `Uninitialized`, `Waiting` for the placeholder, `Off`, `Enabled`).
  Enabled, it calls GPUI's activation, feeds every `TreeUpdate` through `accesskit_consumer` (the changed nodes and
  those focus moved between) to the owner, and calls deactivation when forced off.
- **Owner** ([owner.rs](../crates/web/src/semantics/owner.rs)): Flutter's update loop. Nodes update themselves and
  their roles, then children (the longest run that did not move stays put, [children.rs](../crates/web/src/semantics/children.rs)),
  then positions; unreachable nodes go (DOM focus inside one goes back to GPUI's IME mirror unless the update focuses
  something, so keys keep reaching GPUI); then focus, span sizes, scroll positions and `aria-owns`; custom action
  buttons follow their node last.
- **Nodes** ([node.rs](../crates/web/src/semantics/node.rs)): the one place that reads AccessKit: role → Flutter
  flags (`ROLES`), actions both ways (`ACTIONS`). [role.rs](../crates/web/src/semantics/role.rs) picks the role by
  Flutter's precedence and says what each is made of (element, ARIA role, behaviours).
- **DOM**: `<px-semantics-host>` after the canvas (moved along when the app moves the canvas), on its box,
  `scale(1/devicePixelRatio)` (bounds are device pixels), `pointer-events: none`; one
  `<px-semantics id="px-<window>-semantic-node-N">` per node (Flutter's `flt-` names with `px-`; `DomIds` puts the
  window in, as a page may hold many, [web-islands.md](web-islands.md)), the root `filter: opacity(0%)` and, as GPUI's root node has no bounds, the canvas's size; AccessKit's
  `author_id` is `px-semantics-identifier`. A grafted tree's nodes get ids mixed with their tree's index.

## Roles

Each role's element and ARIA, text fields (which share focus with gpui_platform_web's IME mirror), native views and the input
going back to GPUI: [web-a11y-roles.md](web-a11y-roles.md).

## Turning it on

`SemanticsMode::Auto` (default, Flutter's): the enabler ([helper.rs](../crates/web/src/semantics/helper.rs)) shows an
"Enable accessibility" placeholder: desktop, a 1×1 button at (-1, -1); mobile, a button over the canvas taking no pointer events (a finger reaches GPUI), activated by
a tap exactly at its centre. Once on, it stays on. Force it: `parallax::web::set_semantics_mode(cx,
SemanticsMode::On)` (or `Off`, which tears the tree down and stops GPUI building it).

Text scale ([patch 0078](../patches/0078-web-text-scale.patch)): `App::text_scale_factor` is the root font size over
16 px (the browser's font size setting), followed by a hidden paragraph's `ResizeObserver`, logged on change.

Custom actions (GPUI patch 0120) are Parallax's: each is a transparent `<button>` inside its node's element, named by
the action, whose click sends AccessKit `CustomAction` ([widgets-a11y-actions.md](widgets-a11y-actions.md)).

## Tests

- Host: `cargo test -p parallax-web` (role precedence, AccessKit → Flutter fields, child moves, placements, the
  enabler's and the mode's tables).
- Browser: Flutter's semantics and text field test cases as rows (and the platform view, graft and root rows), in
  headless Chrome:
  `CHROMEDRIVER=<chromedriver> CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p
  parallax-web --target wasm32-unknown-unknown --test semantics` (wasm-bindgen-test-runner at the lock file's
  version, a chromedriver matching the browser) ([tests/semantics.rs](../crates/web/tests/semantics.rs)).
- hello: [web-a11y-checks.mjs](../scripts/web-a11y-checks.mjs) `<hello url> <chromium port>` (`--dump` prints the tree; CDP client: [cdp.mjs](../scripts/cdp.mjs)):
  the placeholder, activation, the host's box and scale, every row of hello's
  [expected table](../examples/hello/a11y/expected.json) as Chromium's accessibility layer reads it (the dialog's
  after opening it), Click, the check box and the slider reaching GPUI, the text field handing focus to the IME mirror
  and typing reaching GPUI, the dialog's focus, the text scale, then the focus hand-over again on a phone profile.
  `<native-view url> <port> native-view`: each native view's placeholder owns its element. CI's `gate5 web` runs
  hello at scales 1 and 2, and the native-view example. Firefox is not covered: the script reads Chromium's
  accessibility tree over CDP.
- Owed by the owner: VoiceOver with Safari (macOS, iPad), NVDA with Chrome, TalkBack with Chrome on the emulator.

---
*Last updated: 2026-12-09 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
