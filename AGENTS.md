# AGENTS.md

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

For anyone, agent or human, changing *this repo*. Building an app with Parallax? You only need the
[skill](skills/parallax/SKILL.md).

**Parallax is a UI framework.** You write an app once, in Rust, and it runs on Android, iOS, the web, macOS, Windows and
Linux: our own widgets, layout, motion and theming, the operating system's own views and services where only the real
thing will do, one command to every target. GPUI is the engine inside, as our patched fork (`parallax-gpui*`).
[What is ours and what is GPUI's](docs/rules/gaps.md).

## Core tenets

1. **Port before write.** Copy proven code near-verbatim and write only the glue. Upstream GPUI first, Flutter second,
   then other permissive sources. [Porting](docs/rules/porting.md)
2. **Never edit `upstream/` or `build/`.** GPUI changes only through `patches/`: small, one concern, with a written
   reason. [Patch rules](docs/rules/patches.md)
3. **Dependencies point one way.** Parallax depends on GPUI, never the reverse. Apps and plugins depend on the facade
   `parallax` only.
4. **Settled decisions stay settled.** Only the owner reopens one. [Decisions](#find-what-you-need)
5. **Caveman Code.** Behaviour is data, state is one enum, then the simplest thing that works. No hidden state, no
   hidden behaviour. [Code style](docs/rules/code-style.md)
6. **Errors are typed.** No `unwrap`, `panic!` or `todo!` in library code; every `unsafe` says why it is sound.
7. **Credit every port.** File header, ledger row, licence, `NOTICE`. Copyleft code (GPL, LGPL, MPL) is never copied,
   Zed's editor crates included.
8. **Nothing public without the owner.** No upstream issue, PR or post; write a draft in `drafts/` and show it. Filing
   upstream is paused.
9. **Our own widgets first, features as crates.** One neutral look whose every number is a field; the real OS view is an
   inlay; OS looks are frozen. New features ship as plugin crates, and the core takes what every app needs.
   [Product decisions](docs/rules/decisions-product.md)
10. **Docs change with the code,** in the same commit, short and linked. [Writing docs](docs/rules/writing-docs.md)

## Before you finish a change

`cargo fmt --all`, `cargo clippy --workspace --all-targets`, `scripts/ci-docs-check.py`. A test your change breaks is
fixed with it; write new tests, or run whole suites, only when the owner asks (CI runs them). One concern per commit,
imperative subject. Build with `CARGO_BUILD_JOBS=6`, at most two emulators at once, and shut down what you started.
Pushing, merging and releasing wait for the owner. [Workflow](docs/rules/workflow.md)

## Find what you need

Follow one link, then the links in it. Every rule file links up to here and across to its neighbours.

| You are about to | Read |
|---|---|
| find a crate or a folder | [repo layout](docs/rules/repo-layout.md) |
| write Rust, Java, Swift or a test | [code style, errors, tests](docs/rules/code-style.md) |
| port code from anywhere | [porting](docs/rules/porting.md) → [from Flutter](docs/flutter.md), [credits](docs/credits.md) |
| change GPUI | [patch rules](docs/rules/patches.md) → [writing a patch](docs/patches.md), [patch list](docs/patch-list.md), [GPUI decisions](docs/rules/decisions-gpui.md) |
| sync upstream | [upstream](docs/upstream.md) → [its surprises](docs/upstream-notes.md), [fork crates](docs/gpui-fork-crates.md) |
| touch Android, iOS, gestures or platform feel | [platform decisions](docs/rules/decisions-platforms.md) → [Android](docs/android.md), [behaviour table](docs/behaviour.md), [touch and mouse](docs/touch-and-mouse.md) |
| touch widgets, motion, accessibility or the CLI | [product decisions](docs/rules/decisions-product.md) → [widgets](docs/widgets.md), [motion](docs/motion.md), [CLI](docs/cli.md) |
| touch inlays, islands or native views | [inlays](docs/inlay.md), [native islands](docs/native-islands.md), [web islands](docs/web-islands.md), [native views](docs/native-view.md) |
| write a plugin | [plugins](docs/plugins.md) → [API stability](docs/api-stability.md) |
| write docs, a guide page or the skill | [writing docs](docs/rules/writing-docs.md) → [docs site](docs/docs-site.md) |
| finish a change, release | [workflow](docs/rules/workflow.md) → [releasing](docs/releasing.md), [CI](docs/ci.md) |
| know what is still open | [known gaps](docs/known-gaps.md), [flaky checks](docs/known-flaky.md) |
| anything else | [docs index](docs/README.md) |

**Code comments cite rules by name:** "patch rule N" is in [patches](docs/rules/patches.md), "porting rule N" (or
"Flutter rule N") in [porting](docs/rules/porting.md), "Errors", "Tests" and "No hidden behaviour" in
[code style](docs/rules/code-style.md), and "Decisions: …" in the decision file for
[GPUI](docs/rules/decisions-gpui.md), [platforms](docs/rules/decisions-platforms.md) or
[product](docs/rules/decisions-product.md).
