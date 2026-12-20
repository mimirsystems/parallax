//! Every picture in Paraphrase. Photos, HDR photos, avatars and banners are real files made offline by
//! `examples/demo/tools` (paraphrase-images): AVIF renditions with a WebP fallback, HDR as a 10-bit PQ AVIF or an
//! Ultra HDR JPEG, each with its BlurHash (catalog.rs, generated). A `Picture` draws as a client would: the
//! BlurHash at once, the rendition fitting the drawn size decoded in the background, then a fade in.
//!
//! Link cards and video posters are still small SVG documents drawn from a seed (`Art`); motion posts are looping
//! canvases that stop drawing off screen.
//!
//! The files ship as the app's assets (`app.assets`, docs/cli-assets.md) and load at run time, off the main thread,
//! when first drawn (`SOURCES` below says how per target): a file next to the binary or in the bundle, the APK's
//! `assets/` through its `AssetManager` on Android, a URL fetched by GPUI's image loader on the web.
//!
//! To add an SVG style: a `Style` variant, a row in `STYLES` and its arm in `svg`. To add a photo: a row in the
//! tool's tables, then rerun it.

#[cfg(target_os = "android")]
mod apk;
mod blurhash;
mod catalog;

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use parallax::gpui::{
    AnyElement, App, Bounds, Corners, ElementId, Hsla, Image, ImageFormat, ImageSource,
    ImgResourceLoader, InteractiveElement as _, IntoElement as _, ObjectFit, ParentElement as _,
    PathBuilder, Pixels, Styled as _, StyledImage as _, Window, canvas, div, fill, img, point, px,
    rgb,
};
use parallax::motion::Spring;
use parallax::prelude::ImplicitExt as _;
#[cfg(not(target_os = "android"))]
use parallax_inlay::bundled_asset_address;

use crate::data::Rng;

pub use catalog::Pic;

/// How a file is encoded (the tool's `Encoding`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    /// 8-bit AVIF: what the app asks for first.
    Avif,
    /// WebP: drawn when an AVIF fails to decode.
    Webp,
    /// A 10-bit PQ AVIF (BT.2020): HDR light in the signal itself.
    AvifPq,
    /// An Ultra HDR JPEG: an SDR JPEG any decoder shows, plus a gain map up to HDR.
    UltraHdr,
    /// A file as the person picked it (compose): one rendition, any format GPUI decodes.
    Original,
}

/// One generated picture's catalog row: its largest size, alt text, BlurHash and files (encoding, width, path in
/// `assets/`).
pub struct Row {
    pub width: u32,
    pub height: u32,
    pub alt: &'static str,
    pub blurhash: &'static str,
    pub files: &'static [(Encoding, u32, &'static str)],
}

/// The image source for the `assets/` file `path`, by target: GPUI reads a file path or fetches a URL itself (and
/// finds AVIF and HDR files by their bytes, docs/hdr-images.md); Android's files are inside the APK, so the demo's
/// own loader reads them through the `AssetManager` (art/apk.rs).
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
fn source(path: &'static str) -> ImageSource {
    ImageSource::Resource(std::path::PathBuf::from(bundled_asset_address(path).as_ref()).into())
}

#[cfg(target_family = "wasm")]
fn source(path: &'static str) -> ImageSource {
    ImageSource::Resource(parallax::gpui::Resource::Uri(
        bundled_asset_address(path).into(),
    ))
}

#[cfg(target_os = "android")]
fn source(path: &'static str) -> ImageSource {
    ImageSource::Custom(Arc::new(move |window, cx| apk::load(path, window, cx)))
}

/// Whether `source` has decoded, asking for it if not: GPUI decodes off the main thread and redraws the view
/// asking once it is done.
fn decoded(source: &ImageSource, window: &mut Window, cx: &mut App) -> bool {
    match source {
        ImageSource::Resource(resource) => matches!(
            window.use_asset::<ImgResourceLoader>(resource, cx),
            Some(Ok(_))
        ),
        ImageSource::Custom(load) => matches!(load(window, cx), Some(Ok(_))),
        ImageSource::Image(image) => image.clone().use_render_image(window, cx).is_some(),
        ImageSource::Render(_) => true,
    }
}

/// The encoding drawn when another fails to decode (a client's fallback); `None`: nothing to fall back to.
/// To add one: a row.
const FALLBACKS: [(Encoding, Option<Encoding>); 5] = [
    (Encoding::Avif, Some(Encoding::Webp)),
    (Encoding::Webp, None),
    (Encoding::AvifPq, None),
    (Encoding::UltraHdr, None),
    (Encoding::Original, None),
];

/// The device pixels `Picture::image` is picked for: a feed column at 1×. Screens that know their size pick.
const DEFAULT_PIXELS: f32 = 680.;

/// The BlurHash placeholder's width in pixels (Wolt's advice: 32 is plenty; GPUI scales it up smoothly).
const PLACEHOLDER: usize = 32;

/// A picture's files and facts, decoded lazily by GPUI.
#[derive(Clone)]
pub struct Picture {
    /// Width over height.
    pub aspect: f32,
    pub alt: &'static str,
    /// The BlurHash, decoded to a tiny image (`None` if the hash is malformed).
    pub placeholder: Option<Arc<Image>>,
    /// The first encoding's rendition for `DEFAULT_PIXELS`: what screens that don't pick a size draw.
    pub image: ImageSource,
    files: Vec<(Encoding, u32, ImageSource)>,
}

impl Picture {
    fn new(row: &'static Row) -> Self {
        let files: Vec<(Encoding, u32, ImageSource)> = row
            .files
            .iter()
            .map(|(encoding, width, path)| (*encoding, *width, source(path)))
            .collect();
        let aspect = row.width as f32 / row.height.max(1) as f32;
        let height = ((PLACEHOLDER as f32 / aspect).round() as usize).clamp(4, 96);
        let placeholder = blurhash::decode(row.blurhash, PLACEHOLDER, height, 1).map(|rgb| {
            let mut ppm = format!(
                "P6
{PLACEHOLDER} {height}
255
"
            )
            .into_bytes();
            ppm.extend(rgb);
            Arc::new(Image::from_bytes(ImageFormat::PNM, ppm))
        });
        let mut picture = Picture {
            aspect,
            alt: row.alt,
            placeholder,
            image: ImageSource::Image(Arc::new(Image::from_bytes(ImageFormat::PNG, Vec::new()))),
            files,
        };
        if let Some(first) = picture.files.first().map(|(e, _, _)| *e)
            && let Some(image) = picture.pick(first, DEFAULT_PIXELS)
        {
            picture.image = image;
        }
        picture
    }

    /// A photo the person picked (`aspect` wide): its one file, no placeholder.
    pub fn upload(image: Arc<Image>, aspect: f32) -> Self {
        Picture {
            aspect,
            alt: "A photo",
            placeholder: None,
            image: ImageSource::Image(image.clone()),
            files: vec![(Encoding::Original, u32::MAX, ImageSource::Image(image))],
        }
    }

    /// The `n`th feed photo, round the catalog: a stand-in photo.
    pub fn sample(n: usize) -> Self {
        Picture::new(&catalog::PICS[n % catalog::PICS.len()])
    }

    /// The feed photo or HDR photo `pic`.
    pub fn of(pic: Pic) -> Self {
        Picture::new(&catalog::PICS[pic as usize])
    }

    /// Person `user`'s avatar (the first person's past the end).
    pub fn avatar(user: usize) -> Self {
        Picture::new(catalog::AVATARS.get(user).unwrap_or(&catalog::AVATARS[0]))
    }

    /// Person `user`'s profile banner.
    pub fn banner(user: usize) -> Self {
        Picture::new(catalog::BANNERS.get(user).unwrap_or(&catalog::BANNERS[0]))
    }

    /// The `encoding` file for `pixels` device pixels across: the smallest at least that wide, else the largest;
    /// `None` if the picture has no such encoding.
    pub fn pick(&self, encoding: Encoding, pixels: f32) -> Option<ImageSource> {
        let mut widths: Vec<&(Encoding, u32, ImageSource)> = self
            .files
            .iter()
            .filter(|(e, _, _)| *e == encoding)
            .collect();
        widths.sort_by_key(|(_, w, _)| *w);
        widths
            .iter()
            .find(|(_, w, _)| *w as f32 >= pixels)
            .or(widths.last())
            .map(|(_, _, image)| image.clone())
    }

    /// The file for `width` logical pixels in `window` (its scale factor applied).
    pub fn at(&self, encoding: Encoding, width: Pixels, window: &Window) -> ImageSource {
        self.pick(encoding, f32::from(width) * window.scale_factor())
            .unwrap_or_else(|| self.image.clone())
    }
}

/// How a picture fills its frame: the two of GPUI's `ObjectFit`s the app draws with, so a match on it (post.rs: a
/// video tile plays only when it covers) stays exhaustive.
#[derive(Clone, Copy)]
pub enum Fit {
    /// Cropped to fill: tiles, avatars, banners.
    Cover,
    /// Whole, letterboxed: the viewer.
    Contain,
}

impl Fit {
    fn object_fit(self) -> ObjectFit {
        match self {
            Fit::Cover => ObjectFit::Cover,
            Fit::Contain => ObjectFit::Contain,
        }
    }
}

/// `picture` filling its parent (`fit`: cropped to cover it, or contained in it) as a client draws it: the BlurHash first, the `encoding`
/// rendition for `width` logical pixels decoded off the main thread, faded in once it is ready (at once when it was
/// decoded before). `id` keys the fade; it must be unique in the window. `corners` rounds it (a parent's
/// `overflow_hidden` clips to a rectangle, so a rounded frame's pictures round themselves).
// The frame (width, corners, fit) is three plain values at every call; a struct for them would be built once per call.
#[allow(clippy::too_many_arguments)]
pub fn picture(
    id: impl Into<ElementId>,
    picture: &Picture,
    encoding: Encoding,
    width: Pixels,
    corners: Corners<Pixels>,
    fit: Fit,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let file = picture.at(encoding, width, window);
    let ready = decoded(&file, window, cx);
    let shown = window.animated(id, if ready { 1f32 } else { 0. }, Spring::GENTLE, cx);
    let fallback = FALLBACKS
        .iter()
        .find(|(e, _)| *e == encoding)
        .and_then(|(_, f)| *f)
        .and_then(|f| picture.pick(f, f32::from(width) * window.scale_factor()));
    let round = move |image: parallax::gpui::Img| {
        image
            .rounded_tl(corners.top_left)
            .rounded_tr(corners.top_right)
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right)
    };
    let mut image = round(img(file))
        .size_full()
        .object_fit(fit.object_fit())
        .opacity(shown);
    if let Some(fallback) = fallback {
        image = image.with_fallback(move || {
            round(img(fallback.clone()))
                .size_full()
                .object_fit(fit.object_fit())
                .into_any_element()
        });
    }
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .children(picture.placeholder.clone().filter(|_| shown < 1.).map(|p| {
            round(img(p))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(fit.object_fit())
        }))
        .child(image)
        .into_any_element()
}

/// Five colours, darkest first. To add a palette: a row.
pub const PALETTES: [[u32; 5]; 10] = [
    [0x1A0B2E, 0x3D1A6E, 0xFF4A1C, 0xFF9A3C, 0xFFD56B],
    [0x04293A, 0x064663, 0x0F9B8E, 0x7BDFF2, 0xECFEFF],
    [0x0F0C29, 0x302B63, 0x7F5A83, 0xF08A5D, 0xFFCF9C],
    [0x132A13, 0x31572C, 0x4F772D, 0x90A955, 0xECF39E],
    [0x2B0A3D, 0x8338EC, 0xFF006E, 0xFB5607, 0xFFBE0B],
    [0x0B132B, 0x1C2541, 0x3A506B, 0x5BC0BE, 0xE0FBFC],
    [0x141414, 0x3D3D3D, 0x8A8A8A, 0xFF4A1C, 0xF5F5F5],
    [0x3D2C2E, 0xA26769, 0xD5B9B2, 0xF4A259, 0xECE2D0],
    [0x10002B, 0x240046, 0x5A189A, 0x9D4EDD, 0xE0AAFF],
    [0x001219, 0x005F73, 0x0A9396, 0xEE9B00, 0xE9D8A6],
];

/// What a generated picture looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Ridges under a sky and a sun: a "photo".
    Landscape,
    /// Blurred colour blobs: avatars, banners.
    Marble,
    /// Big soft colour fields: a mesh gradient.
    Mesh,
    /// Flat circles, half discs and bars.
    Bauhaus,
    /// Stacked sine waves.
    Waves,
    /// Rings and planets on a dark sky.
    Orbits,
}

/// The styles a post's photo is drawn from at random. To add one: a row.
pub const PHOTO_STYLES: [Style; 5] = [
    Style::Landscape,
    Style::Mesh,
    Style::Bauhaus,
    Style::Waves,
    Style::Orbits,
];

/// A generated picture: its aspect and the image GPUI paints (made once, here).
#[derive(Clone)]
pub struct Art {
    /// Width over height.
    pub aspect: f32,
    pub image: Arc<Image>,
}

impl Art {
    /// `style` from `seed`, `aspect` wide per unit of height: a photo, 480 px on its long side (GPUI rasterizes an
    /// SVG at twice its size).
    pub fn new(style: Style, seed: u64, aspect: f32) -> Self {
        Art::sized(style, seed, aspect, 480.)
    }

    /// As `new`, `long` px on the long side.
    pub fn sized(style: Style, seed: u64, aspect: f32, long: f32) -> Self {
        let (w, h) = match aspect >= 1. {
            true => (long, long / aspect),
            false => (long * aspect, long),
        };
        let svg = svg(style, seed, w, h);
        Art {
            aspect,
            image: Arc::new(Image::from_bytes(ImageFormat::SVG, svg.into_bytes())),
        }
    }
}

/// `#rrggbb` for SVG.
fn css(color: u32) -> String {
    format!("#{color:06x}")
}

/// `a` to `b` by `t` per channel.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
        ((x + (y - x) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// The SVG document for `style` from `seed`, `w` by `h`.
fn svg(style: Style, seed: u64, w: f32, h: f32) -> String {
    let mut rng = Rng::new(seed ^ 0x9E37_79B9_7F4A_7C15);
    let p = PALETTES[rng.below(PALETTES.len())];
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}"><defs><filter id="b" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="{}"/></filter></defs>"#,
        w.min(h) * 0.12
    );
    // Writing to a String cannot fail.
    let _ = match style {
        Style::Landscape => landscape(&mut s, &mut rng, p, w, h),
        Style::Marble => blobs(&mut s, &mut rng, p, w, h, 3, 0.55),
        Style::Mesh => blobs(&mut s, &mut rng, p, w, h, 5, 0.75),
        Style::Bauhaus => bauhaus(&mut s, &mut rng, p, w, h),
        Style::Waves => waves(&mut s, &mut rng, p, w, h),
        Style::Orbits => orbits(&mut s, &mut rng, p, w, h),
    };
    s.push_str("</svg>");
    s
}

fn landscape(s: &mut String, rng: &mut Rng, p: [u32; 5], w: f32, h: f32) -> std::fmt::Result {
    let (sx, sy, r) = (w * rng.range(0.2, 0.8), h * rng.range(0.25, 0.5), h * 0.09);
    write!(
        s,
        r#"<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="0.7" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><radialGradient id="sun"><stop offset="0" stop-color="{}" stop-opacity="0.8"/><stop offset="1" stop-color="{}" stop-opacity="0"/></radialGradient><rect width="{w}" height="{h}" fill="url(#sky)"/><circle cx="{sx}" cy="{sy}" r="{}" fill="url(#sun)"/><circle cx="{sx}" cy="{sy}" r="{r}" fill="{}"/>"#,
        css(p[1]),
        css(p[3]),
        css(p[4]),
        css(p[4]),
        css(p[4]),
        r * 5.,
        css(mix(p[4], 0xFFFFFF, 0.5)),
    )?;
    for layer in 0..4 {
        let t = layer as f32 / 3.;
        let base = h * (0.55 + 0.13 * t);
        let colour = mix(mix(p[2], p[1], 0.4), p[0], t);
        write!(s, r#"<path fill="{}" d="M0 {h}"#, css(colour))?;
        let steps = 14;
        for i in 0..=steps {
            let x = w * i as f32 / steps as f32;
            let y = base - h * (0.18 - 0.04 * t) * rng.range(0.1, 1.);
            write!(s, " L{x:.1} {y:.1}")?;
        }
        write!(s, r#" L{w} {h} Z"/>"#)?;
    }
    Ok(())
}

fn blobs(
    s: &mut String,
    rng: &mut Rng,
    p: [u32; 5],
    w: f32,
    h: f32,
    count: usize,
    size: f32,
) -> std::fmt::Result {
    write!(
        s,
        r#"<rect width="{w}" height="{h}" fill="{}"/>"#,
        css(p[rng.below(2)])
    )?;
    write!(s, r#"<g filter="url(#b)">"#)?;
    for _ in 0..count {
        let colour = p[2 + rng.below(3)];
        let (cx, cy) = (w * rng.range(0., 1.), h * rng.range(0., 1.));
        let (rx, ry) = (
            w * size * rng.range(0.3, 0.7),
            h * size * rng.range(0.3, 0.7),
        );
        write!(
            s,
            r#"<ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{rx:.1}" ry="{ry:.1}" fill="{}" transform="rotate({:.0} {cx:.1} {cy:.1})"/>"#,
            css(colour),
            rng.range(0., 180.)
        )?;
    }
    s.push_str("</g>");
    Ok(())
}

fn bauhaus(s: &mut String, rng: &mut Rng, p: [u32; 5], w: f32, h: f32) -> std::fmt::Result {
    write!(
        s,
        r#"<rect width="{w}" height="{h}" fill="{}"/>"#,
        css(p[4])
    )?;
    let cell = w.min(h) / 2.;
    for i in 0..6 {
        let (x, y) = (w * rng.range(0., 0.85), h * rng.range(0., 0.8));
        let colour = css(p[rng.below(4)]);
        let size = cell * rng.range(0.4, 1.1);
        match i % 3 {
            0 => write!(
                s,
                r#"<circle cx="{x:.1}" cy="{y:.1}" r="{:.1}" fill="{colour}"/>"#,
                size / 2.
            )?,
            1 => write!(
                s,
                r#"<path d="M{x:.1} {y:.1} a{r:.1} {r:.1} 0 0 1 {d:.1} 0 Z" fill="{colour}"/>"#,
                r = size / 2.,
                d = size
            )?,
            _ => write!(
                s,
                r#"<rect x="{x:.1}" y="{y:.1}" width="{:.1}" height="{:.1}" fill="{colour}" transform="rotate({:.0} {x:.1} {y:.1})"/>"#,
                size,
                size * 0.3,
                rng.range(-30., 30.)
            )?,
        }
    }
    Ok(())
}

fn waves(s: &mut String, rng: &mut Rng, p: [u32; 5], w: f32, h: f32) -> std::fmt::Result {
    write!(
        s,
        r#"<rect width="{w}" height="{h}" fill="{}"/>"#,
        css(p[0])
    )?;
    for band in 0..5 {
        let base = h * (0.25 + 0.15 * band as f32);
        let (amp, freq, phase) = (
            h * rng.range(0.04, 0.1),
            rng.range(1., 3.),
            rng.range(0., 6.),
        );
        write!(
            s,
            r#"<path fill="{}" d="M0 {h} L0 {base:.1}"#,
            css(p[1 + band % 4])
        )?;
        for i in 0..=40 {
            let x = w * i as f32 / 40.;
            let y = base + amp * (phase + freq * std::f32::consts::TAU * x / w).sin();
            write!(s, " L{x:.1} {y:.1}")?;
        }
        write!(s, r#" L{w} {h} Z" opacity="0.92"/>"#)?;
    }
    Ok(())
}

fn orbits(s: &mut String, rng: &mut Rng, p: [u32; 5], w: f32, h: f32) -> std::fmt::Result {
    let (cx, cy) = (w * rng.range(0.3, 0.7), h * rng.range(0.35, 0.65));
    write!(
        s,
        r#"<radialGradient id="sky" cx="{:.2}" cy="{:.2}" r="0.9"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></radialGradient><rect width="{w}" height="{h}" fill="url(#sky)"/>"#,
        cx / w,
        cy / h,
        css(p[1]),
        css(p[0])
    )?;
    for i in 0..60 {
        let _ = i;
        write!(
            s,
            r#"<circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="white" opacity="{:.2}"/>"#,
            w * rng.range(0., 1.),
            h * rng.range(0., 1.),
            rng.range(0.4, 1.4),
            rng.range(0.2, 0.9)
        )?;
    }
    write!(
        s,
        r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{:.1}" fill="{}" filter="url(#b)" opacity="0.7"/>"#,
        h * 0.2,
        css(p[3])
    )?;
    for ring in 1..5 {
        let r = h * 0.12 * ring as f32;
        write!(
            s,
            r#"<ellipse cx="{cx:.1}" cy="{cy:.1}" rx="{:.1}" ry="{:.1}" fill="none" stroke="{}" stroke-opacity="0.45" stroke-width="1.2"/>"#,
            r * 1.6,
            r * 0.6,
            css(p[4])
        )?;
        let a = rng.range(0., std::f32::consts::TAU);
        write!(
            s,
            r#"<circle cx="{:.1}" cy="{:.1}" r="{:.1}" fill="{}"/>"#,
            cx + r * 1.6 * a.cos(),
            cy + r * 0.6 * a.sin(),
            h * 0.025 * rng.range(0.6, 1.6),
            css(p[2 + ring % 3])
        )?;
    }
    write!(
        s,
        r#"<circle cx="{cx:.1}" cy="{cy:.1}" r="{:.1}" fill="{}"/>"#,
        h * 0.07,
        css(p[4])
    )
}

/// A looping motion post's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionKind {
    /// The mark's three bars striking across with echoes (the brand's motion rule).
    Strike,
    /// Dots running round tilted rings.
    Orbit,
    /// An equalizer of rounded bars.
    Equalizer,
}

/// A motion post: its kind, palette and loop length.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub kind: MotionKind,
    pub palette: [u32; 5],
    pub period: Duration,
}

/// A looping generated animation filling its parent. It draws the loop's phase from the clock (so a paused loop
/// resumes in step) and asks for the next frame only while it is on screen and motion isn't reduced: off screen it
/// costs nothing.
pub fn motion(id: impl Into<ElementId>, m: Motion) -> AnyElement {
    let frames = canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let on_screen = bounds.intersects(&window.content_mask().bounds);
            if on_screen && !cx.reduce_motion() {
                window.request_animation_frame();
            }
            let now = web_time::SystemTime::now()
                .duration_since(web_time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();
            let period = m.period.as_secs_f64().max(0.1);
            let t = ((now % period) / period) as f32;
            window.paint_quad(fill(bounds, rgb(m.palette[0])));
            paint_motion(m, t, bounds, window, cx);
        },
    )
    .size_full();
    div().id(id).size_full().child(frames).into_any_element()
}

fn paint_motion(m: Motion, t: f32, b: Bounds<Pixels>, window: &mut Window, _: &mut App) {
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    let at = |x: f32, y: f32| point(b.origin.x + px(x), b.origin.y + px(y));
    let colour = |c: u32, a: f32| Hsla { a, ..rgb(c).into() };
    let tau = std::f32::consts::TAU;
    match m.kind {
        MotionKind::Strike => {
            for (bar, lift) in [(0usize, 0.24f32), (1, 0.12), (2, 0.)] {
                for echo in 0..4 {
                    let phase = (t + bar as f32 * 0.08 - echo as f32 * 0.025).rem_euclid(1.);
                    let x = -0.3 * w + 1.6 * w * phase;
                    let (bh, bw) = (h * 0.6, w * 0.07);
                    let y = h * (0.2 + lift);
                    let mut path = PathBuilder::fill();
                    path.move_to(at(x, y + bh));
                    path.line_to(at(x + bw, y + bh));
                    path.line_to(at(x + bw + bh * 0.2, y));
                    path.line_to(at(x + bh * 0.2, y));
                    path.close();
                    let shade = [0xFFFFFF, 0x8A8A8A, 0x3D3D3D][bar];
                    let tint = if echo == 0 { shade } else { m.palette[3] };
                    if let Ok(path) = path.build() {
                        window.paint_path(path, colour(tint, 1. - echo as f32 * 0.28));
                    }
                }
            }
        }
        MotionKind::Orbit => {
            let (cx, cy) = (w / 2., h / 2.);
            for ring in 0..3 {
                let (rx, ry) = (
                    w * (0.18 + 0.12 * ring as f32),
                    h * (0.1 + 0.08 * ring as f32),
                );
                for dot in 0..8 {
                    let a = tau * (t * (1. + ring as f32 * 0.5) + dot as f32 / 8.);
                    let r = 2. + 3. * (1. + a.sin()) / 2.;
                    let c = at(cx + rx * a.cos() - r, cy + ry * a.sin() - r);
                    window.paint_quad(
                        fill(
                            Bounds::new(c, parallax::gpui::size(px(2. * r), px(2. * r))),
                            colour(m.palette[2 + ring], 0.6 + 0.4 * a.sin().abs()),
                        )
                        .corner_radii(px(r)),
                    );
                }
            }
            let r = h * 0.08;
            window.paint_quad(
                fill(
                    Bounds::new(
                        at(cx - r, cy - r),
                        parallax::gpui::size(px(2. * r), px(2. * r)),
                    ),
                    colour(m.palette[4], 1.),
                )
                .corner_radii(px(r)),
            );
        }
        MotionKind::Equalizer => {
            let bars = 24;
            let gap = w / bars as f32;
            for i in 0..bars {
                let v = 0.5
                    + 0.5
                        * (tau * (t * 2. + i as f32 * 0.13)).sin()
                        * (tau * (t + i as f32 * 0.05)).cos();
                let bh = h * (0.12 + 0.7 * v);
                let x = i as f32 * gap + gap * 0.2;
                window.paint_quad(
                    fill(
                        Bounds::new(
                            at(x, (h - bh) / 2.),
                            parallax::gpui::size(px(gap * 0.6), px(bh)),
                        ),
                        colour(m.palette[1 + i % 4], 1.),
                    )
                    .corner_radii(px(gap * 0.3)),
                );
            }
        }
    }
}

/// The Parallax mark (assets/brand/mark.svg), as provided: never recoloured. Made once (the store keeps it).
pub fn mark() -> Arc<Image> {
    Arc::new(Image::from_bytes(
        ImageFormat::SVG,
        include_bytes!("../../../assets/brand/mark.svg").to_vec(),
    ))
}
