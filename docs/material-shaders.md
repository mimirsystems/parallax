# Material shaders (user shaders)

An app's own WGSL drawn as an element's backdrop, beside the built-in glass ([material.md](material.md)). Fork patch
[0154](../patches/0154-material-shader-hook.patch): `material_shader.rs`, the prelude `material_prelude.wgsl`, the
stage `material_stage.wgsl`, and `custom_material.rs` in each renderer.

## Writing one

```wgsl
// material prelude 1
fn material(i: MaterialInput) -> vec4<f32> {
    let tint = mix(i.params[0], i.params[1], i.local.y / i.size.y);
    return vec4<f32>(mix(backdrop(i.local, 8.0), tint.rgb, tint.a), 1.0);
}
```

- The first line names the prelude version it was written for. `fn material` returns each pixel's colour (not
  premultiplied); the stage clips it to the element's rounded shape and content mask and applies its opacity.
- `MaterialInput`: `local`, `size` (logical px), `sdf` (to the rounded edge, negative inside), `normal`, `time`
  (seconds since the window opened, at paint), `scale`, `params: array<vec4<f32>, 8>`.
- Helpers: `sd_rounded_rect(p, half_size, radius)`, `sd_continuous_rect(p, half_size, radius)` (the continuous
  corner, [corner-shapes.md](corner-shapes.md); `sdf` and `normal` follow the element's `corner_shape`), and
  `backdrop(pos, blur)`: what is behind at `pos` blurred by
  `blur` logical px. Calling it makes the renderer capture first; set the material's `reach` to how far outside its
  bounds it reads, blur included.
- Names starting with `prelude_` are reserved. A shader binds no resources of its own.

## Using one

```rust
let gradient = cx.register_material_shader(GRADIENT_WGSL)?;          // once, at startup
let material = CustomMaterial::new(gradient, fallback).param(0, top).param(1, bottom).reach(8.);
slider.part(SliderPart::Track, |s| s.backdrop(material))
```

`CustomMaterial` is `#[non_exhaustive]` with `const fn` setters; `Backdrop::Custom` (or `.into()`) puts it in a style,
so part × state styling carries it and its params animate like any style value. Example: the Materials screen of
[examples/widgets](examples-widgets.md): a ripple on a button's surface, a gradient over the backdrop on a slider track.

## Registration

`App::register_material_shader(wgsl) -> Result<ShaderId, ShaderError>` checks everything once, never per frame. The
source (first, so error lines are its own), the prelude and the stage are parsed and validated by naga 31 (wgpu 31's),
then translated for the platform's renderer. The id hashes the source; registering it again returns the same id.

| `ShaderError` | When | Rows (`material_shader::tests::registration_checks_the_shader`) |
|---|---|---|
| `PreludeVersion { found, provided }` | first line missing or another version | `a shader for another prelude version`, `... names no prelude version` |
| `Parse { message, line, column }` | not WGSL | `bad WGSL is a parse error on its own line` |
| `MissingEntryPoint` | no `fn material(i: MaterialInput) -> vec4<f32>` | `a missing entry point`, `an entry point with another signature` |
| `Invalid { message }` | doesn't validate, or binds its own resources | `a type error does not validate`, `a shader binding its own resources` |
| `Translate { language, message }` | naga can't write its MSL or HLSL | `registered_shaders_translate_for_every_renderer` |

## Fallback

- The Solid tier ([material.md](material.md#tiers-one-table)) inserts the material's fallback quad, as for the
  built-in material: `scene::tests::custom_materials_are_drawn_where_they_were_painted`.
- At draw, a shader the registry doesn't know, one whose pipeline failed (logged once, never retried) or one reading a
  backdrop the renderer didn't capture draws the fallback material: the registry's built-in shader filling the
  fallback colour in the element's shape (rows above: `an unknown shader draws its fallback`).

## Renderers

How each backend compiles and draws a shader, how one reads the backdrop, and what it costs per frame:
[material-shaders-renderers.md](material-shaders-renderers.md).

---
*Last updated: 2026-12-04 · Audited for Parallax 0.10.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
