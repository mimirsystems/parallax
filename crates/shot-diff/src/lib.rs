//! Screenshot comparison for Gate 10 (docs/shot-diff.md): images decoded from PNG (or touch-inject's raw dump),
//! cropped by accessibility bounds, and measured with pixelmatch (diff pixels), CIEDE2000 (colour) and SSIM
//! (structure); stable captures follow Playwright's rule (`stable`). Dev-only, never published.

pub mod ciede2000;
pub mod pixelmatch;
pub mod ssim;
pub mod stable;

/// Errors of decoding, encoding and comparing images.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot decode the image: {0}")]
    Decode(String),
    #[error("cannot encode the image: {0}")]
    Encode(String),
    #[error("{0}")]
    SizeMismatch(String),
    #[error("{rect:?} is not inside the {width}x{height} image")]
    Outside { rect: Rect, width: u32, height: u32 },
}

/// A rectangle in image pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// An 8-bit RGBA image, rows top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// touch-inject's raw screenshot: a 16-byte header whose first two little-endian words are width and height, then
/// RGBA rows (crates/touch-inject, scripts/pixels.py).
const RAW_HEADER: usize = 16;

impl Image {
    /// A PNG (any bit depth and colour type, made 8-bit RGBA) or a touch-inject raw screenshot.
    pub fn decode(bytes: &[u8]) -> Result<Image, Error> {
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Self::decode_raw(bytes);
        }
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_transformations(
            png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
        );
        let mut reader = decoder
            .read_info()
            .map_err(|e| Error::Decode(e.to_string()))?;
        let size = reader
            .output_buffer_size()
            .ok_or_else(|| Error::Decode("image too large".into()))?;
        let mut buffer = vec![0; size];
        let info = reader
            .next_frame(&mut buffer)
            .map_err(|e| Error::Decode(e.to_string()))?;
        buffer.truncate(info.buffer_size());
        // After EXPAND and ALPHA every pixel has an alpha byte: gray+alpha or RGBA.
        let rgba = match info.color_type {
            png::ColorType::Rgba => buffer,
            png::ColorType::GrayscaleAlpha => buffer
                .as_chunks::<2>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[0], p[0], p[1]])
                .collect(),
            other => {
                return Err(Error::Decode(format!(
                    "unexpected PNG colour type {other:?} after expansion"
                )));
            }
        };
        Ok(Image {
            width: info.width,
            height: info.height,
            rgba,
        })
    }

    fn decode_raw(bytes: &[u8]) -> Result<Image, Error> {
        let word = |at: usize| {
            bytes
                .get(at..at + 4)
                .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
        };
        let (Some(width), Some(height)) = (word(0), word(4)) else {
            return Err(Error::Decode("neither a PNG nor a raw screenshot".into()));
        };
        let rgba = bytes.get(RAW_HEADER..).unwrap_or_default().to_vec();
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4));
        if width == 0 || height == 0 || expected != Some(rgba.len()) {
            return Err(Error::Decode(format!(
                "a raw {width}x{height} screenshot with {} bytes",
                rgba.len()
            )));
        }
        Ok(Image {
            width,
            height,
            rgba,
        })
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| Error::Encode(e.to_string()))?;
        writer
            .write_image_data(&self.rgba)
            .map_err(|e| Error::Encode(e.to_string()))?;
        writer.finish().map_err(|e| Error::Encode(e.to_string()))?;
        Ok(out)
    }

    /// The image as a display of `bits` red, green and blue bits shows it: each channel keeps its top bits, widened
    /// back to 8 by repeating them (4 to 8 bits each) (how a GPU expands a narrow unorm channel). Alpha is kept. A renderer on an RGB 565
    /// surface (the Android emulator's GL, docs/known-gaps.md) is compared with a reference shown at `[5, 6, 5]`.
    pub fn at_depth(&self, bits: [u32; 3]) -> Image {
        // Bits 4 to 8: the top bits, then as many again from their top (5 bits 11010 → 11010 110).
        let widen = |value: u8, bits: u32| {
            let bits = bits.clamp(4, 8);
            let top = u32::from(value) >> (8 - bits);
            ((top << (8 - bits)) | (top >> (2 * bits - 8))) as u8
        };
        let rgba = self
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| {
                [
                    widen(p[0], bits[0]),
                    widen(p[1], bits[1]),
                    widen(p[2], bits[2]),
                    p[3],
                ]
            })
            .collect();
        Image {
            rgba,
            ..self.clone()
        }
    }

    pub fn crop(&self, rect: Rect) -> Result<Image, Error> {
        // Compared in u64: u32 addition of a hostile rect wraps past the check.
        let outside = u64::from(rect.x) + u64::from(rect.width) > u64::from(self.width)
            || u64::from(rect.y) + u64::from(rect.height) > u64::from(self.height);
        if outside {
            return Err(Error::Outside {
                rect,
                width: self.width,
                height: self.height,
            });
        }
        let stride = self.width as usize * 4;
        let rgba = (rect.y..rect.y + rect.height)
            .flat_map(|y| {
                let start = y as usize * stride + rect.x as usize * 4;
                self.rgba[start..start + rect.width as usize * 4]
                    .iter()
                    .copied()
            })
            .collect();
        Ok(Image {
            width: rect.width,
            height: rect.height,
            rgba,
        })
    }

    /// One byte per pixel, 1 inside any of `rects` (given in this image's pixels), for the metrics' ignore masks.
    pub fn mask(&self, rects: &[Rect]) -> Vec<u8> {
        let (width, height) = (self.width as usize, self.height as usize);
        let mut mask = vec![0; width * height];
        for rect in rects {
            for y in (rect.y as usize).min(height)
                ..(rect.y as usize)
                    .saturating_add(rect.height as usize)
                    .min(height)
            {
                for x in (rect.x as usize).min(width)
                    ..(rect.x as usize)
                        .saturating_add(rect.width as usize)
                        .min(width)
                {
                    mask[y * width + x] = 1;
                }
            }
        }
        mask
    }

    fn pixel(&self, i: usize) -> [u8; 3] {
        [self.rgba[i * 4], self.rgba[i * 4 + 1], self.rgba[i * 4 + 2]]
    }
}

/// The two crops' numbers (docs/shot-diff.md): what the Gate 10 thresholds are written in.
#[derive(Clone, Debug, PartialEq)]
pub struct Metrics {
    /// Pixels compared (not masked).
    pub pixels: usize,
    /// pixelmatch's mismatched pixels at `PIXELMATCH_THRESHOLD`, anti-aliasing excluded.
    pub diff_pixels: usize,
    /// CIEDE2000 between the two crops' pixels: mean, 95th percentile and maximum.
    pub mean_delta_e: f64,
    pub p95_delta_e: f64,
    pub max_delta_e: f64,
    /// Grayscale SSIM; `None` when the crop is smaller than SSIM's window or wholly masked.
    pub ssim: Option<f64>,
    /// Each crop's content bounds: the pixels that differ from the crop's top-left pixel by more than
    /// `CONTENT_DELTA_E`, so a widget's drawn edge inside its accessibility bounds.
    pub content: [Option<Rect>; 2],
}

/// pixelmatch's threshold for `Metrics::diff_pixels` (the plan's level 2 and 3 rule).
pub const PIXELMATCH_THRESHOLD: f64 = 0.1;
/// ΔE2000 from the background that counts as content (a just noticeable difference is about 1; 2 keeps
/// anti-aliasing noise and compression out).
pub const CONTENT_DELTA_E: f64 = 2.0;

impl Metrics {
    pub fn diff_ratio(&self) -> f64 {
        if self.pixels == 0 {
            0.0
        } else {
            self.diff_pixels as f64 / self.pixels as f64
        }
    }

    /// One JSON object, for the scripts.
    pub fn to_json(&self) -> String {
        let rect = |r: &Option<Rect>| {
            r.map_or("null".into(), |r| {
                format!("[{}, {}, {}, {}]", r.x, r.y, r.width, r.height)
            })
        };
        let number = |v: Option<f64>| v.map_or("null".into(), |v| format!("{v:.6}"));
        format!(
            "{{\"pixels\": {}, \"diff_pixels\": {}, \"diff_ratio\": {:.6}, \"mean_delta_e\": {:.4}, \
             \"p95_delta_e\": {:.4}, \"max_delta_e\": {:.4}, \"ssim\": {}, \"content\": [{}, {}]}}",
            self.pixels,
            self.diff_pixels,
            self.diff_ratio(),
            self.mean_delta_e,
            self.p95_delta_e,
            self.max_delta_e,
            number(self.ssim),
            rect(&self.content[0]),
            rect(&self.content[1])
        )
    }
}

/// Measures two equally sized images; `ignore` (one byte per pixel, non-zero to skip) masks text and other parts
/// the metrics leave out.
pub fn metrics(a: &Image, b: &Image, ignore: Option<&[u8]>) -> Result<Metrics, Error> {
    if a.width != b.width || a.height != b.height {
        return Err(Error::SizeMismatch(format!(
            "{}x{} against {}x{}: crop both to one size first",
            a.width, a.height, b.width, b.height
        )));
    }
    let (width, height) = (a.width as usize, a.height as usize);
    let options = pixelmatch::Options {
        threshold: PIXELMATCH_THRESHOLD,
        ignore_mask: ignore,
        ..Default::default()
    };
    let diff_pixels = pixelmatch::pixelmatch(&a.rgba, &b.rgba, None, width, height, &options)?;
    let kept = |i: usize| ignore.is_none_or(|mask| mask[i] == 0);
    let mut deltas: Vec<f64> = (0..width * height)
        .filter(|&i| kept(i))
        .map(|i| {
            ciede2000::delta_e_ciede2000(
                ciede2000::rgb2lab(a.pixel(i)),
                ciede2000::rgb2lab(b.pixel(i)),
            )
        })
        .collect();
    deltas.sort_by(f64::total_cmp);
    let pixels = deltas.len();
    let mean_delta_e = if pixels == 0 {
        0.0
    } else {
        deltas.iter().sum::<f64>() / pixels as f64
    };
    let p95_delta_e = deltas
        .get((pixels * 95 / 100).min(pixels.saturating_sub(1)))
        .copied()
        .unwrap_or(0.0);
    let max_delta_e = deltas.last().copied().unwrap_or(0.0);
    let ssim = if width < 7 || height < 7 {
        None
    } else {
        ssim::structural_similarity(
            &ssim::rgb2gray(&a.rgba),
            &ssim::rgb2gray(&b.rgba),
            width,
            height,
            1.0,
            ignore,
        )?
    };
    Ok(Metrics {
        pixels,
        diff_pixels,
        mean_delta_e,
        p95_delta_e,
        max_delta_e,
        ssim,
        content: [content(a), content(b)],
    })
}

/// The bounds of the pixels that differ from the top-left pixel by more than `CONTENT_DELTA_E`.
fn content(image: &Image) -> Option<Rect> {
    if image.width == 0 || image.height == 0 {
        return None;
    }
    let width = image.width as usize;
    let background = ciede2000::rgb2lab(image.pixel(0));
    let inside = (0..width * image.height as usize).filter(|&i| {
        ciede2000::delta_e_ciede2000(background, ciede2000::rgb2lab(image.pixel(i)))
            > CONTENT_DELTA_E
    });
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for i in inside {
        let (x, y) = (i % width, i / width);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
    }
    (x0 != usize::MAX).then(|| Rect {
        x: x0 as u32,
        y: y0 as u32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    })
}

/// The centred `width` × `height` part of `rect`: two apps' crops of one widget differ by a few pixels, so both are
/// cut to their common size about their centres before the metrics.
pub fn centred(rect: Rect, width: u32, height: u32) -> Rect {
    Rect {
        x: rect.x.saturating_add(rect.width.saturating_sub(width) / 2),
        y: rect
            .y
            .saturating_add(rect.height.saturating_sub(height) / 2),
        width: width.min(rect.width),
        height: height.min(rect.height),
    }
}
