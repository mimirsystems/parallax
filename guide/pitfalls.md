# Things that trip people up

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** what we found while testing 0.10 on emulators, a Windows PC and phone browsers, and what to do about
each. A line goes when its fix ships. What Parallax leaves open on purpose is in the repo's
[known gaps](../docs/known-gaps.md).

## Android emulator

- **The emulator crashes a few seconds after it starts.** Its host graphics modes crash on some Linux machines. Start
  it with the guest renderer: `emulator -avd <name> -gpu guest`. Parallax then draws with GL, which is what it picks
  on emulators anyway.
- **A debug build crashed as soon as a native view showed** (before 0.10.0). The emulator's Vulkan driver crashes on
  wgpu's debug labels. 0.10.0 turns them off on emulators; set `WGPU_DEBUG=1` to turn them back on.

## Windows

- **A console window opens beside the app.** An app made by `cargo parallax new` before 0.10 lacks the line that
  makes a release build a GUI program. Put it at the top of `src/main.rs`:

  ```rust
  #![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
  ```

  A debug build keeps its console, so you still see the log.
- **Notifications show nothing**, though `show` returns `Ok`. An app run straight from its `.exe` (not installed from
  an MSIX) has no app identity, and Windows drops its toasts. Call
  `cx.set_app_identity("<your app id>", "<your app name>")` before the first one; 0.11 does it for you from
  parallax.toml.
- **The log fills with `RefCell already borrowed` while the print dialog is open.** The dialog runs inside the click
  that opened it, and its repaints find the app busy. Printing works, page range included; 0.11 moves the dialog off
  the click.
- **An MSIX refuses to install.** Windows installs only signed packages, and an MSIX needs `[windows] publisher` in
  parallax.toml to match the certificate's subject. For a test install, sign with a self-signed certificate you trust
  on that machine only.

## Web islands on phones

- **The page won't scroll past a demo.** An island marked `touch="demo"` or `pointer-input="island-only"` keeps every
  touch. Leave both off: the default, `shared-with-page`, gives the page every vertical drag the view doesn't use.
- **The page won't scroll past a scrolling list in an island.** Our own scroll containers (`VirtualList` and the
  others) still take every vertical drag over them, even at their ends. Until 0.11 fixes it, keep a scrolling island
  shorter than the screen, or give the page room around it to swipe.
- **A pinch zooms the page, not the view.** A view that pinches needs `pointer-input="island-only"`.

---
*Last updated: 2026-12-16 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
