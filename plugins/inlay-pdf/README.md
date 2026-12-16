# parallax-inlay-pdf

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

PDF pages in a Parallax app: PDFKit, Android's PdfRenderer, PDFium. On [`parallax-inlay`](https://docs.rs/parallax-inlay).

```toml
[dependencies]
parallax = "0.10"
parallax-inlay = "0.10"
parallax-inlay-pdf = "0.10"
```

```rust
use parallax_inlay::Inlay;
use parallax_inlay_pdf::{PdfView, PdfViewInlayExt as _};

Inlay::new("contract", PdfView::new("https://example.com/contract.pdf").page_index(self.page))
    .size_full()
    .placeholder("Opening")
    .on_page_index_changed(cx.listener(|this, page: &i32, _, cx| {
        this.page = *page;
        cx.notify();
    }))
```

What draws it on each system, and every option: [Inlays](https://xuckless.github.io/parallax/docs/inlays.html).

## Compatibility

| parallax-inlay-pdf | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
