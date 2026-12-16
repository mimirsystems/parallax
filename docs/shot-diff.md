# shot-diff

[crates/shot-diff](../crates/shot-diff/) measures screenshots for the look checks ([looks-checks.md](looks-checks.md)):
dev-only, never published, every part ported with its tests as rows ([tests/rows.rs](../crates/shot-diff/tests/rows.rs)).

| Module | Ported from | What it gives |
|---|---|---|
| [pixelmatch.rs](../crates/shot-diff/src/pixelmatch.rs) | mapbox/pixelmatch v8.0.0 (ISC, [ledger](../third_party/pixelmatch/PORTED.md)) | differing pixels: OKLab HyAB distance over `threshold` (1 = black against white), anti-aliasing excluded; the diff image |
| [ciede2000.rs](../crates/shot-diff/src/ciede2000.rs) | scikit-image 0.26.0 `rgb2lab`, `deltaE_ciede2000` (BSD-3, [ledger](../third_party/scikit-image/PORTED.md)) | colour difference per pixel; about 1 is just noticeable |
| [ssim.rs](../crates/shot-diff/src/ssim.rs) | scikit-image `rgb2gray`, `structural_similarity` | structure: 7×7 windows, 1 identical, below 0.9 visibly different |
| [stable.rs](../crates/shot-diff/src/stable.rs) | Playwright `expectScreenshot` step 2 and `compareImages` (Apache-2.0, [ledger](../third_party/playwright/PORTED.md)) | `Capture`: screenshots until two in a row match (waits 0, 100, 250, 500, 1000 ms; five tries); `Comparator`: pixelmatch with `maxDiffPixels` / `maxDiffPixelRatio` |

`metrics(a, b, mask)` ([lib.rs](../crates/shot-diff/src/lib.rs)) gives one crop's numbers: diff pixels at threshold
0.1, mean, 95th percentile and maximum ΔE00, grayscale SSIM, and each crop's content bounds (pixels more than ΔE00 2
from its top-left pixel: the widget's drawn edge). A mask leaves pixels out (text, later).

## The command line

```
shot-diff compare <a.png> <b.png> [--rect x,y,w,h] [--rect-b x,y,w,h] [--mask x,y,w,h]… [--depth r,g,b] [--diff out.png]
shot-diff stable --out <png> [--threshold t] -- <capture command…>
```

`compare` crops a by `--rect` and b by `--rect-b` (two apps place a widget apart), cuts both to their common size
about their centres and prints the metrics as one JSON line. `--depth 5,6,5` first shows both crops as a display
of that many bits per channel does (`Image::at_depth`: top bits, widened by repeating them), so a renderer on a
narrow surface is judged against the reference at the depth it can show. `stable` runs a command whose stdout is a PNG (or
touch-inject's raw dump) until the screen stands still and writes the last shot; exit 1 when it never does.
widgets_checks.py's `shot` step calls it with each backend's `capture_command`.

## Extending

A new metric is a port first (scikit-image, OpenCV's Apache code) with its test values as rows. Never commit an OS
screenshot as a fixture: the pixelmatch fixtures are its own test images.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
