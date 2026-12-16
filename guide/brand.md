# Brand

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

The Parallax brand, as the brand kit defines it. One idea: **one scene seen from many viewpoints**, drawn square, from
one sheared bar. Files are in [assets/brand/](../assets/brand/).

![Parallax mark](../assets/brand/mark.svg) ![Parallax wordmark](../assets/brand/wordmark.svg)

| Asset | File |
|---|---|
| Mark | [mark.svg](../assets/brand/mark.svg) |
| Wordmark | [wordmark.svg](../assets/brand/wordmark.svg) (dark on light, white on dark) |
| App icon | [parallax-app-icon.svg](../assets/brand/parallax-app-icon.svg) |
| Hero animation | [hero-animated.svg](../assets/brand/hero-animated.svg) |
| Feature icons | `icon-platforms`, `-touch`, `-widgets`, `-motion`, `-glass`, `-hdr`, `-native`, `-access` (`.svg`) |

## Mark

Three sheared bars, near first: white, steel, graphite. Depth is value: the nearer the bar, the lighter it is.
Geometry in a 120 by 120 box, corners bottom-left, bottom-right, top-right, top-left:

```
near  8,112  30,112  46,32  24,32     white
mid   40,100 62,100  78,20  56,20      steel
far   72,88  94,88  110,8   88,8       graphite
```

## Wordmark

PARALLAX is constructed from the same sheared bar, 688 by 100, one group of polygons per letter. Use the SVG; never
retype it.

## Tokens

| Token | Value | Use |
|---|---|---|
| Black | `#000000` | ground |
| Carbon | `#141414` | ruled lines |
| Graphite | `#3D3D3D` | far |
| Steel | `#8A8A8A` | mid, labels |
| Ash | `#D4D4D4` | body |
| White | `#FFFFFF` | near |
| Tube | `#FF4A1C` | the one accent: strikes, hovers, impact frames |

Type: **Geist** 800 uppercase for display, 400 for body, 500 for labels. **Geist Mono** only for code.

## Rules

- Square. No corner radius. Rules and outlines are 2 px.
- Monochrome plus the tube colour, which appears only while something changes.
- Depth is value: never add a colour to say where something is.
- Motion: things strike on and off rather than fade; moving things leave short echoes. No full-screen flashes, and
  `prefers-reduced-motion` shows the finished state.
- Use the SVGs as provided: the mark's values are its depth, so do not recolour it.

## Platform logos

The hero animation shows platform marks folding into the mark, and only there. Everywhere else, describe a platform
in words. Fine print that stays under any use:

> Apple, Android, Windows, Linux and WebAssembly marks belong to their owners; shown to name the platforms Parallax
> runs on; no affiliation or endorsement.

Parallax is not affiliated with Zed Industries or Google. The brand is the owner's own and is not covered by the code's
Apache-2.0 licence ([assets/brand/README.md](../assets/brand/README.md)).

Up: [Guide](README.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
