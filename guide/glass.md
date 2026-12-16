# Glass and materials

> **AI agents: read SKILL.md first** — https://xuckless.github.io/parallax/skill.md (repo: skills/parallax/SKILL.md).

**In short:** a surface that shows what is behind it, blurred, bent or tinted, with one call. And when glass isn't
enough, you write the surface yourself as a small shader.

## The story

A menu opens over a photo. Make it solid and you lose the photo, and with it your sense of where you are. Make it
see-through and you can't read the menu. Frosted glass is the old answer to that: the shapes behind stay, the detail
goes, and your eye knows what is in front.

On a screen this is real work. To draw glass you must first know everything behind it, so it can't be a colour, it has
to be a *material*. Parallax does that work in GPUI's renderer and hands you one word for it. A shader is the same
door left open: you get the pixels behind, and decide what your surface does with them. Water, foil, a glow that
follows a finger.

Nobody is left out. On an old graphics card, or for someone who asked their system for less transparency, the same
element draws in a solid colour you chose. Same app, still readable.

```rust demo=glass
fn demo_glass(_window: &mut Window, _cx: &mut App) -> impl IntoElement {
    use parallax::{gpui::BackdropMaterial, prelude::*};
    div().relative().p_6()
        .child(div().absolute().inset_0().flex().children(
            [0xef4444, 0x22c55e, 0x3366cc, 0xeab308].map(|color| div().flex_1().h_full().bg(rgb(color))),
        ))
        .child(div().rounded(px(16.)).p_4().backdrop(BackdropMaterial::glass()).child("Glass"))
}
```

`BackdropMaterial::glass()` is the house finish, `clear()` has no frost or milk, `frosted(radius)` blurs only. Change a
field with the setter of the same name. The element's corner radii and `corner_shape` apply.

## It degrades, never breaks

`Window::material_tier()` is the lowest of: the GPU (Vulkan, Metal, D3D12, WebGPU draw `Full`; GL and WebGL2 `Blur`;
a native software adapter such as llvmpipe, or none, `Solid`), reduce transparency (`Solid`), and the app's cap
(`App::set_material_tier_cap`). A solid fallback colour draws when glass cannot. Over a video or another native view,
glass needs a picture of it: [live images](../docs/live-images.md#glass-over-a-native-view).

## In themes and widgets

`theme.material` gives each surface a `Material::Solid` or `Material::Backdrop`; [looks](looks.md) fill it.
`GlassGroup` melts its children's glass into one shape:

```rust
GlassGroup::new().merge(px(9.)).child(first).child(second)
```

Glass behaviours a look can switch on: a glow where you press, morphing popovers, sheet detents, edge fades.

## Shape, shadow and light

`BackdropMaterial::glass()` is clean: a flat sheet with a bright edge (a 0 bezel). Three more fields make it a
pane you can place:

- `shadow`: the soft shadow glass casts around its edge, dropped a little below it (0 is none, about 0.22 a pane's).
- `light_x`, `light_y`: where the light comes from, per material; every edge facing it brightens.
- `shape`: glass cut from a drawn shape instead of a rounded rectangle.

```rust
let shape = Arc::new(BackdropShape::from_coverage(w, h, &alpha));   // once; alpha is a w x h coverage mask
window.paint_backdrop_shape(bounds, BackdropMaterial { shadow: 0.22, ..BackdropMaterial::glass() }, shape);
```

The Linux, Windows and web renderers draw all three; Metal reads them in a later release.

## Your own shader

A shader is a small program that answers one question, once per pixel: what colour is this spot? You get where the
spot is, how big the element is, the time and eight values of your own. [Make your own widget](make-a-widget.md) has a
working one inside a button.

```rust
let id = cx.register_material_shader(WGSL)?;                  // once, at startup
let material = CustomMaterial::new(id, fallback).param(0, top).param(1, bottom).reach(8.);
Button::new("b").part(ButtonPart::Surface, |style| style.backdrop(material))
```

```wgsl
// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let tint = mix(i.params[0], i.params[1], i.local.y / i.size.y);      // your two colours, top to bottom
    return vec4<f32>(mix(backdrop(i.local, 8.0), tint.rgb, tint.a), 1.0); // over what is behind, blurred by 8 px
}
```

Register it once, keep the id, and animate it by changing a `param`. A mistake in the WGSL is an error with its line
when you register it, not a black square later.

Reference: [material](../docs/material.md), [shaders](../docs/material-shaders.md),
[widgets glass](../docs/widgets-glass.md).

Next: [HDR](hdr.md). Up: [Looks](looks.md).

---
*Last updated: 2026-12-14 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
