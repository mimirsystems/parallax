# parallax-print

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

Print a PDF with the OS's own print dialog.

```rust
use std::path::Path;
use parallax_print::print_pdf;

print_pdf(Path::new("/path/report.pdf"), "Report", window, cx).detach_and_log_err(cx);   // Task<Result<(), Error>>
```

The task ends when the document went to the printer, or with `Error::CancelledByPerson` when the dialog was closed. To print
something else, render it to a PDF first.

## What it adds to an app

| | |
|---|---|
| Permissions, entitlements | none (macOS sandboxed apps need the Printing entitlement, `com.apple.security.print`) |
| Libraries | `PDFKit` on the Mac; UIKit's printing on iPhone; Android's `PrintManager` |
| Native code | Apple: `Print.swift`, Android: `Print.java` (both ported from expo-print), compiled by `cargo parallax` |
| Other targets | `Error::NotAvailable` (Windows and Linux) |

## Compatibility

| parallax-print | parallax | Rust |
|---|---|---|
| 0.9.x | 0.9.x | 1.100.0 |
