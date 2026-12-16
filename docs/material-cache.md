# Backdrop captures, the pyramid cache and the frame-time governor

Fork patch [0156](../patches/0156-backdrop-cache-governor.patch). One plan, in GPUI's `backdrop_plan.rs`, decides
what every renderer captures ([wgpu](material-wgpu.md), [Metal](material-metal.md),
[Direct3D 11](material-directx.md)); the renderers only copy, blur and draw it. Types and tiers:
[material.md](material.md).

## The plan, per frame

| Step | Rule |
|---|---|
| readers | each backdrop, and each custom material whose shader reads the backdrop: drawn area (bounds ∩ mask) grown by its reach, clipped to the frame |
| regions | every reader alone, then the pair that saves the most merges into the earlier capture, until none saves (`merge_spans`); past `MERGE_CAP` (32) readers, each batch's readers first join by their cell of a 4 × 4 grid over the frame in one pass, and more than 32 spans skip the pairwise search, so a frame weighs at most 32³ / 2 pairs (`many_panes_plan_under_a_bounded_cost`: 200 panes) |
| saving | `merge_saving`: both areas + `REGION_COST` (128²) + `SPLIT_COST` (512²) when the later one is its batch's only capture, minus the union's area; never across a capture that missed something drawn under the later one |
| key | every primitive drawn under the region's rect before its capture (bytes without draw order), an earlier reader with its own region's key, the rect, the renderer's frame key; a transformed sprite counts everywhere; a video surface leaves no key |
| draws | each reading batch draws one run of consecutive elements per region, from that region's pyramid; a batch with no capture of its own doesn't split the pass |

So far-apart panes of one batch capture a rect each, a grid of near panes stays one capture, and a later batch over
an unchanged backdrop (custom materials, then glass, in one toolbar) reads the earlier capture with no second split.

## The pyramid cache

`PyramidCache<T>` finds a pyramid by what it holds (key, rect, levels), not by batch index: a reorder keeps every
pyramid, two regions with one key share one. On a miss it recycles a pyramid idle since before the last frame,
else allocates while within budget, else recycles one the last frame used. **Bound:** idle pyramids are kept while a
window's pyramids total at most `PYRAMID_CACHE_BUDGET`, 32 MiB (a 1080p full-frame pyramid is about 12 MiB); the
ones the last frame drew from always stay. An animated region takes turns with two pyramids and allocates nothing
once warm. Rows: `the_cache_reuses_by_key_within_its_budget`, `recycling_picks_an_idle_pyramid_that_fits`.

## The governor

`MaterialGovernor` is one more input of `tier()`. Every 45 frames (the owner's glass shader (private) rule) it
judges their mean GPU time: over 24 ms is slow (one tier down, Full → Blur → Solid), under 12 ms is good. It steps
back up after `patience` good windows in a row; patience starts at 2 and doubles at each step down, up to 64, so a
tier that doesn't fit is retried ever more rarely. `govern(state, verdict)` is the whole transition table
(`the_governor_steps_by_its_table`). A tier change refreshes the window. Only frames that drew glass (a backdrop, or
a custom material that reads it, at any tier) count, so slow frames without glass never lower it.

`PlatformWindow::gpu_frame_time()` feeds it: wgpu with timestamp queries where the adapter has them (none on GL and
WebGL2, whose windows keep their tier), Metal from each command buffer's GPU start and end, Direct3D 11 with
timestamp queries. Each reads a ring without waiting.

Metal can't capture from a drawable the layer vended before it turned readable (`framebufferOnly`): such a region
draws nothing that frame, and `PlatformWindow::needs_redraw` asks the window for the next one.

## Numbers

GPU ms per 1080p frame, mean of 120 (`backdrop_follow_up_times`, run with `scripts/patch-test.sh
backdrop_follow_up_times --ignored --nocapture`; `VK_ICD_FILENAMES` picks lavapipe). Capturing: something under
every pane changes each frame.

| Scene | RTX 5060 before → after | lavapipe before → after |
|---|---|---|
| 10 far-apart panes, capturing | 0.192 → 0.127 | 7.77 → 4.13 |
| 10 far-apart panes, reusing | 0.120 → 0.131 | 3.38 → 4.00 |
| custom materials then glass over one backdrop, capturing | 0.249 → 0.152 | 11.83 → 5.76 |
| the same, reusing | fails before (globals left bound) → 0.127 | fails before → 5.32 |

Ten regions cost ten draws where a reused union cost one: about 1 µs a region on the RTX, 60 µs on lavapipe.
Metal (pixl-mac, M2 Pro, `gpu_time`, 1170 × 2532, 10 panes): moving 1.97 → 1.94 ms, still 1.22 ms (0152 measured 1.19).

Governor under load (`governor_steps_under_load`, lavapipe, 2560 × 1600, 20 heavy panes capturing): Full 47.9 ms →
Blur 35.8 ms → Solid 6.9 ms; after 8 good windows Blur again (42.9 ms) → Solid, now waiting 16.

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
