# parallax-style

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

CSS-, Tailwind- and Framer-Motion-like styling and motion for [Parallax](https://github.com/xuckless/parallax) apps. It
keeps the plugin contract (docs/plugins.md): it depends on the `parallax` facade only.

```toml
[dependencies]
parallax = "0.10"
parallax-style = "0.10"
```

- `transition`: animate changes to an element's style (CSS `transition`, `@starting-style`); colours blend in OKLab.
- `variants`: Tailwind variants (`data-[state]:`, `md:`, `dark:`, `motion-reduce:`).
- `layout_id`: shared-element and layout morphs (Framer Motion's `layoutId` and `layout`).
- `choreo`: stagger and keyframes with loop, reverse and mirror repeats.
- `scroll`: scroll and view timelines (`animation-timeline: scroll()` / `view()`).
- `aliases`: Tailwind's `ease-*` and `duration-*` tokens and named animations (`animate-in fade-in zoom-in-95`,
  `slide-in-from-top-2`, `animate-ping`, `animate-pulse`, `animate-bounce`, `animate-spin`).

Guide: docs/plugin-style.md and docs/plugin-style-motion.md.

## Compatibility

| parallax-style | parallax | Rust |
|---|---|---|
| 0.10.x | 0.10.x | 1.100.0 |
| 0.9.x | 0.9.x | 1.100.0 |
| 0.8.x | 0.8.x | 1.100.0 |

## Licence

Apache-2.0 ([LICENSE](LICENSE)), with ported code under BSD-3-Clause (Flutter's `BoxShadow.lerpList`,
[LICENSE-FLUTTER](LICENSE-FLUTTER)) and MIT (Motion's stagger, [LICENSE-MOTION](LICENSE-MOTION); Tailwind CSS and
tailwindcss-animate values, [LICENSE-TAILWIND](LICENSE-TAILWIND)). Credits in [NOTICE](NOTICE).
