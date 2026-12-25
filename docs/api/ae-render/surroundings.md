---
title: "Surroundings"
description: "The sky and the haze, as pictures for the GPU."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/surroundings.rs"
generated: true
---

# Surroundings

```rust
use astra_engine_client::render::Surroundings;
```

The sky and the haze, as pictures for the GPU. Copies are the same.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Nothing around. |
| [`show_sky`](#show_sky) | Shows this sky on all surfaces from now on, or none. |
| [`set_ground`](#set_ground) | The light that the ground sends up, which is mirrored below the horizon and shines on what faces down. |
| [`show_haze`](#show_haze) | Shows this haze in front of see-through surfaces from now on, or none. |

### new

```rust
fn new(gpu: &Gpu) -> Self
```

Nothing around.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)

**Returns** `Self`

### show_sky

```rust
fn show_sky(&self, picture: Option<&TextureView>)
```

Shows this sky on all surfaces from now on, or none. It is a square picture with smaller
versions of itself, each the average of the one before it. `mirror_way` in
[`SURROUNDINGS_WGSL`](index.md#surroundings_wgsl) says which direction is where. The sun is not in it, as it shines on
surfaces by itself.

**Parameters**

- `picture`: `Option<&TextureView>`

### set_ground

```rust
fn set_ground(&self, light: [f32; 3])
```

The light that the ground sends up, which is mirrored below the horizon and shines on what
faces down. Linear red, green and blue.

**Parameters**

- `light`: `[f32; 3]`

### show_haze

```rust
fn show_haze(&self, volume: Option<&TextureView>)
```

Shows this haze in front of see-through surfaces from now on, or none. It is a volume that
is as wide and high as the picture. `haze_in` in [`SURROUNDINGS_WGSL`](index.md#surroundings_wgsl) says how far each
slice is: its end has the light of the air until there, and in alpha what gets through.
Solid things get their haze from whoever draws it.

**Parameters**

- `volume`: `Option<&TextureView>`

## Traits

`Clone`, `Component`, `Resource`
