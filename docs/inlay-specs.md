# Inlay specs: one file per kind

A kind is one TOML file in its plugin's `inlays/` directory. `cargo parallax inlays` ([cli-inlays.md](cli-inlays.md))
writes the generated ends, which are checked in: [inlay-generated.md](inlay-generated.md). The engine:
[inlay.md](inlay.md).

```toml
kind = "switch"                  # unique in an app; names everything below
doc = "An on/off switch."
constructor_props = ["is_on"]    # props the Rust constructor takes, in order
pointer_input = "shared_with_page"   # or "page_only" (the view takes none), "view_only" (the page hears none)
drags_kept_by_view = ["horizontal"]  # only when shared: the drags the page around the view never gets (a map keeps both);
                                 # without them it has those its content can still follow (a web page, a PDF)
stacking = "below_gpui_content"  # the default; or "above_gpui_content", for glass
sized_by_native_view = true
pooled_views_made_ahead = 12     # or `max_live_views = 8`: kept with their state, at most 8
reports_first_frame = false      # the view calls `firstFrameDrawn` before its placeholder goes
parallax_fallback = true         # crate::fallback::switch draws it where the target has no view
apple = true                     # a Swift class SwitchInlay exists; "swiftui": it extends SwiftUIInlayView
android = true                   # a Kotlin class SwitchInlay exists
android_corner_radius = 16.0     # its view is one rounded shape, as big as itself (999.0: a pill); left out: none
rust_targets = []                # "windows", "linux", "web": crate::<target>::switch is its constructor
[props]
is_on = { bool = false }         # type = default
tint_color = { option = "color" } # default None
size = { enum = "Size", default = "regular" }
items = { array = "Item" }       # default empty
player = { native_object = "video_player" }      # a handle; no default, so it must be in `constructor_props`
camera = { record = "MapCamera" }                # default: every field's zero value
insets = { insets = [0.0, 0.0, 0.0, 0.0] }       # top, right, bottom, left
[enums]
Size = ["regular", "small"]
[records.Item]
title = "str"                    # no default: `Item::new(title)` takes it
enabled = { bool = true }        # a default, as a prop's: a method sets it
icon = { option = "InlayIcon" }
tags = { array = "str", default = [] }
[events]
toggled = { value = "bool", updates_prop = "is_on" }   # `value` is optional
[commands]
flash = {}
seek_to_seconds = { value = "f64" }
```

`native_object = true` in place of the view keys (`pointer_input`, `stacking`, …) makes the kind an object: no view. A
file `_shared.toml` holds `[enums]` and `[records]` several kinds use. Scalars: `bool`, `i32`, `f64`, `str`, `color`
(`"#rrggbb"` or `"#rrggbbaa"`), `insets`, `InlayIcon` (parallax-inlay's own); an enum's or record's name; `option` and
`array` of any of them (not an option of an option). At most 64 props.

`pointer_input` and `stacking` are GPUI's `NativeViewPointerInput` and `NativeViewStacking`
([native-view-style.md](native-view-style.md#pointer-input)). An app overrides them per inlay, so a kind says what most
apps want of it: a picture nothing happens on is `page_only`, a control is shared and keeps the drags it lives by, a
page or a PDF is shared and keeps none, so the page around it scrolls.

### Who gets the pointer, by shipped kind

The generator test `every_kind_declares_who_gets_its_pointer` enforces this against every `plugins/*/inlays/*.toml`:
change a declaration and the test fails until the table and its reason change too.

| Kinds | `pointer_input` | Drags kept | Why |
|---|---|---|---|
| `button`, `color_picker_button`, `menu_button`, `stepper`, `pay_button`, `floating_action_button`, `toolbar` | `shared_with_page` | none | a tap; the page scrolls by a drag |
| `switch`, `segmented_control`, `slider`, `tab_bar`, `video_view_with_controls` | `shared_with_page` | horizontal | a sideways drag belongs to the control: a switch, a thumb, a selection, a scrubber |
| `date_picker` | `shared_with_page` | vertical | a vertical drag turns the wheel |
| `map_view` | `shared_with_page` | horizontal, vertical | the map pans both ways |
| `pdf_view`, `web_view` | `shared_with_page` | none | its content answers as it scrolls (its own `can_scroll_towards`); the page has the rest |
| `video_view`, `camera_preview` | `page_only` | none | a picture; the page has every gesture |
| `video_player`, `web_session`, `camera_session` | — | — | objects have no view |

Give a record's field a default unless every app has to say it, and the one an app would expect: an item starts
enabled. A field added later needs one, or `new` changes ([api-stability.md](api-stability.md)).

A name says exactly what it is or does, even if it gets long: an app reads it as a method (`.max_value(10.)`,
`.on_page_index_changed(…)`), far from the spec.

Comment lines right above a key or a `[records.Item]` header become its docs in all three languages. Kinds, props,
fields, variants, events and commands are `snake_case` words a letter starts (`ean13`, not `3d`); enums and records are
`CamelCase`, one namespace per plugin. A name the generated code or a runtime class already uses is refused.

The Android package is `[package.metadata.parallax.inlays] android_package` in the plugin's Cargo.toml.

---
*Last updated: 2026-12-12 · Audited for Parallax 0.9.x*
*If you notice any outdated details or inconsistencies, please [raise an issue](https://github.com/xuckless/parallax/issues).*
