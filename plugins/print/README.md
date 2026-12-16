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
| Linux | the desktop's print portal (`PreparePrint`, `Print`) through ashpd, no GTK |
| Windows | `PrintDlgExW`, and the pages as bitmaps from `Windows.Data.Pdf`: the pages the dialog's range picks (all by default). The dialog is modal inside the click handler, so its repaints log `RefCell already borrowed` errors while it is open |
| Other targets | `Error::NotAvailable` (the web) |

## Compatibility

| parallax-print | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
