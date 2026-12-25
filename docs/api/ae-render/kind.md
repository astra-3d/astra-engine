---
title: "Kind"
description: "How everything of one kind of material gets its look."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/kinds.rs"
generated: true
---

# Kind

```rust
use astra_engine_client::render::Kind;
```

How everything of one kind of material gets its look.

## Fields

### name

`String`

What messages call it.

### wgsl

`Arc<str>`

WGSL with a function `surface(at: Pixel) -> Surface`, see [`SURFACE_WGSL`](index.md#surface_wgsl). It can call

- `own_number(at.material, word) -> f32`, `own_color(at.material, word) -> vec3f` and
  `own_texture(at.material, word) -> u32` for the words of
  [`Scene::set_words`](scene.md#set_words);
- `look_up(texture, uv) -> vec4f` for a texture, `look_up_at(texture, uv, across, down)`
  with how the coordinates change from pixel to pixel, and `look_up_still(texture, uv)` for
  its finest version;
- `to_own(at.thing, way) -> vec3f` for a direction in the world as one on the thing, and
  `from_own` for the inverse;
- `gap(at) -> f32` for the metres to the next solid thing behind it, and
  `picture_behind(at, way, blur) -> vec3f` for how the solid things there look, moved by a
  part of the picture. Both only work for a [`see_through`](kind.md#see_through) kind.

### holes

`bool`

Nothing is drawn where its opacity is below 0.5.

### both_sides

`bool`

It is seen from behind as well.

### see_through

`bool`

Things behind it are seen, as the last fields of `Surface` say. Such things need no order.

### reach

`f32`

How far it moves corners at most, in metres. If it is more than 0, the WGSL has another
function `moved(at: Pixel) -> vec3f`, which gives the way in the world. It cannot call
`look_up`. Everything in the scene is drawn from so much further away, so it should not be
more than needed.

### decal

`bool`

It lies on other things, as a sticker or a stain does. Its mesh is a box, and what is solid
in that gets its look, as much as its opacity says. `uv` and `own` are places in the box,
which is seen from above. It is for solid kinds, and nothing moves its corners.

### extras

[`Extras`](extras.md)

What else its surface has.

## Functions

### solid_wgsl

```rust
fn solid_wgsl(&self) -> String
```

Its WGSL for a pass of its own, with the constants that go before it. Nothing is seen
through it there.

**Returns** `String`

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
