# HDR images

Fork patch [0162](../patches/0162-hdr-images.patch) paints HDR photos: their highlights pass white on an HDR window
([hdr.md](hdr.md)) and roll off onto white on an SDR one. 8-bit images keep today's atlas and code path.

## Using it

Nothing to opt into: `img()` and `Image` find HDR files by their bytes when they decode.

| File | HDR when | Decoder |
|---|---|---|
| PNG (8- or 16-bit) | its `cICP` chunk says PQ (16), HLG (18) or linear (8) | `image`, then the transfer |
| AVIF | its colour (`colr` nclx, else the AV1 header) says PQ, HLG or linear; SDR AVIFs decode too | rav1d ([`sqzer-rav1d`](https://crates.io/crates/sqzer-rav1d)), [`heifer-isobmff`](https://crates.io/crates/heifer-isobmff) |
| JPEG | it carries an Ultra HDR gain map (XMP `hdrgm`, ISO 21496-1) | `image` for both JPEGs |
| OpenEXR, Radiance HDR | always (linear light) | `image` |

Apps with their own float pixels make one with `HdrImage::from_linear(width, height, &rgba)` (linear light, BT.709
primaries, 1.0 = SDR white) and paint `img(Arc::new(RenderImage::from_hdr(image)))`. A live frame (video, a 3D
engine) that already holds half floats uses `HdrImage::from_linear_f16(width, height, &rgba16)`, whose pixels are
`[gpui::f16; 4]`, so they are stored as they are. `HdrImage::render(headroom)` gives the tone mapped pixels;
`tone_map(value, peak, headroom)` is the curve.

Light is relative to SDR white at 203 nits (BT.2408): PQ is decoded to nits and divided by 203, HLG goes through its
OOTF at 1000 nits. BT.2020 and Display P3 primaries are converted to BT.709 (values outside it stay, negative or
above 1, for the extended float surface). Not read: AVIF grids (tiled photos), `irot`/`imir`, ICC profiles, gain
maps over an HDR base, gain map metadata only in ISO 21496-1 binary form (no XMP).

## How it draws

- **One tile per headroom.** `paint_image` keys an HDR image's tile by `HeadroomStep::from_headroom(window.hdr_headroom())`
  (quarter stops, rounded down), in `RenderImageParams::headroom`. `HeadroomStep::SDR` is the image's 8-bit SDR
  rendition, made once at decode, in the 8-bit atlas. Above it the image is tone mapped on the CPU and uploaded as
  `Rgba16Float` to `AtlasTextureKind::PolychromeHdr` textures (wgpu `Rgba16Float`, Metal `RGBA16Float`, D3D11
  `R16G16B16A16_FLOAT`). Tiles stay while unpainted like 8-bit ones, within the window's 64 MiB budget for idle
  tiles, so an image scrolled back into view paints at once; a tile for an older headroom goes once a frame paints a
  newer one.
- **Off the main thread.** A frame that wants a tile the window doesn't hold paints the nearest one it holds (the SDR
  rendition at worst, `stand_in`) and asks for it; after the frame the window tone maps it on the background
  executor, one per image at a time, and draws again when it is made (`HdrToneMaps` in `window.rs`).
- **Texels are extended sRGB**, like the float surfaces, so the sprite shaders sample them as they do 8-bit images:
  no shader changed.
- **Tone map:** the ITU-R BT.2390 EETF (Report BT.2390-10, §5.4.1) on each pixel's brightest channel, from the
  image's peak to the headroom, in PQ space. Light below the knee is kept, so an image that fits is unchanged.
- **Gain map orientation:** the map turns with the base: the primary JPEG's EXIF orientation is applied to both (the map has none of its
  own), and the map is sampled with a scale per axis, so a map that doesn't keep the image's aspect lines up.
- **Gain maps** follow the headroom natively: the map is applied at libultrahdr's weight
  `(log2 headroom − log2 capacity min) / (log2 capacity max − log2 capacity min)`, clamped to 0..1, so an SDR
  window shows the base JPEG and a window with the full capacity shows the full HDR rendition. The maths is ported
  from libultrahdr ([third_party/libultrahdr/PORTED.md](../third_party/libultrahdr/PORTED.md)).
- **Cost:** decoding keeps an HDR image's linear light as `f16` (8 bytes a pixel; a gain map JPEG keeps its 8-bit
  base and map). A headroom change tone maps the image again, off the main thread.
- **AVIF stack:** rav1d decodes on the calling thread and needs about 1.5 MiB of stack in a debug build (about
  400 KiB optimized), more than GPUI's background threads have (Apple's GCD workers: 512 KiB). So each AVIF decodes
  on a scoped thread of its own with 8 MiB, joined by the asset task that asked for it; on wasm32 (no threads) it
  decodes in place, within the module's stack. The workspace and `cargo parallax new`'s template build
  `sqzer-rav1d` at `opt-level = 3` in debug too, which makes AVIFs decode about 30 times faster there (a 1440×1920 AVIF: 3.1 s → 0.1 s on x86_64).

## Checks

- Decode and maths rows: `scripts/patch-test.sh hdr_image` (`decode_rows` over
  [`goldens/hdr-images/`](../goldens/hdr-images/), made by its `make-fixtures.py`; `tone_map_rows`,
  `tone_map_is_monotonic_and_stays_in_the_headroom`, `gain_map_rows`, `renditions_rows`, `headroom_step_rows`,
  `png_cicp_rows`, `gain_map_metadata_rows`; `decode_rows` has a portrait Ultra HDR JPEG with EXIF orientation 6).
- Tile rows: `scripts/patch-test.sh hdr` runs `hdr_tiles_are_tone_mapped_off_the_main_thread_and_kept` (SDR stand-in
  first, the HDR tile once made, kept across a frame without the image) and
  `an_hdr_image_stands_in_with_the_nearest_tile_it_holds`.
- Float read-back rows: `scripts/patch-test.sh hdr_image` also runs wgpu's
  `hdr_image_reads_past_white_on_float_targets` (8-bit target 1.0, extended sRGB 1.612, scRGB 3.0 for a 3× white
  pixel at headroom 4). Metal's `hdr_tile_rows` runs on a Mac from `build/parallax-gpui/`:
  `cargo test -p parallax-gpui-apple --features test-support,objc2-core-video/CVBase --lib -- hdr`. Direct3D 11
  shares the atlas code path (cross-compiled with clippy; run on Windows at the end phase).
- By eye (owner, EDR Mac or iPad): an Ultra HDR photo in a `High` window shows brighter highlights than in a
  `Standard` one, and both look natural.

---
*Last updated: 2026-12-11 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
