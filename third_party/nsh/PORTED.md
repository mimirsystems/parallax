# Code ported from nsh

nsh ([longbridge/nsh](https://github.com/longbridge/nsh)) is Apache-2.0 (`LICENSE-APACHE` here, its root licence file;
Copyright 2026 Longbridge). It has no NOTICE file. Parallax is Apache-2.0 too. Every file that ports nsh code gets one
row (AGENTS.md porting rules 3, 4 and 10 apply as for Flutter). Pinned commit: `e7587d98f`.

Sync rule: when nsh changes a source path below, diff it between the pinned commit and its head and port the fixes
(the Store submission API's changes first).

| nsh path | Commit | Parallax path | Kind (port / oracle / pattern) | Dropped parts |
|---|---|---|---|---|
| `crates/nsh-cli/src/publish_windows.rs` (`Transport`, `Store`, `token`, `submit`, `edit`, `state`, `wait`, the tests) | `e7587d98f` | `crates/cli/src/publish/microsoft_store.rs` | port (Rust) | clap's `Args`, `status` and `doctor` (`--dry-run` checks the credentials and the app); `nsh.json` and the store listing (`[windows] store_product_id`, `--notes`); the `zip` crate (Prism's `zip.rs` writes the upload); `NSH_MS_*` → `PARALLAX_MS_*`; the ZIP assertion in one test |
| `crates/nsh-cli/src/init.rs` (the command's shape: a name, refuse an existing directory, write the files, print the next step) | `e7587d98f` | `crates/cli/src/new.rs` (`Kind`, `create`) | pattern | the TypeScript templates, the template picker, `.nsh/types`. The files are Parallax's own (docs/new-app.md) |

---
*Last updated: 2026-12-15 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
