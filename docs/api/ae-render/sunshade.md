---
title: "SunShade"
description: "How much sunlight gets to places under something that floats."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/shade.rs"
generated: true
---

# SunShade

```rust
use astra_engine_client::render::SunShade;
```

How much sunlight gets to places under something that floats.

## Fields

### map

`TextureView`

What gets through: 1 is all of it. Render targets of the format
[`FORMAT`](sunshade.md#format) and size [`SIZE`](sunshade.md#size) draw into it.

### sampler

`Sampler`

For reading the map.

### area

[`Option<ShadeArea>`](shadearea.md)

What the map shows. Without it nothing takes light away.

## Constants

### FORMAT

```rust
const FORMAT: TextureFormat = wgpu::TextureFormat::R8Unorm;
```

The format of the map.

### LEVELS

```rust
const LEVELS: u32 = 3;
```

How many levels there are, side by side.

### SIZE

```rust
const SIZE: [u32; 2] = _;
```

Width and height of the map in texels.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A map without any shade. |
| [`grid`](#grid) | The distance in metres that the middle has to move by, if one level has `texels` along a side and the finest goes `spread` metres to each side. |
| [`uniform`](#uniform) | The values for the shader, for a camera at this place. |
| [`layout`](#layout) | The layouts of the map and its sampler, for fragment shaders. |
| [`entries`](#entries) | The map and its sampler, for a group with the entries of [`layout`](sunshade.md#layout). |

### new

```rust
fn new(gpu: &Gpu) -> Self
```

A map without any shade.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)

**Returns** `Self`

### grid

```rust
fn grid(spread: f32, texels: u32) -> f64
```

The distance in metres that the middle has to move by, if one level has `texels` along a
side and the finest goes `spread` metres to each side.

**Parameters**

- `spread`: `f32`
- `texels`: `u32`

**Returns** `f64`

### uniform

```rust
fn uniform(&self, camera: Position) -> ShadeUniform
```

The values for the shader, for a camera at this place.

**Parameters**

- `camera`: [`Position`](../ae-world/position.md)

**Returns** [`ShadeUniform`](shadeuniform.md)

### layout

```rust
fn layout(first: u32, visibility: ShaderStages) -> [BindGroupLayoutEntry; 2]
```

The layouts of the map and its sampler, for fragment shaders.

**Parameters**

- `first`: `u32`
- `visibility`: `ShaderStages`

**Returns** `[BindGroupLayoutEntry; 2]`

### entries

```rust
fn entries(&self, first: u32) -> [BindGroupEntry<'_>; 2]
```

The map and its sampler, for a group with the entries of [`layout`](sunshade.md#layout).

**Parameters**

- `first`: `u32`

**Returns** `[BindGroupEntry<'_>; 2]`

## Traits

`Clone`, `Component`, `Debug`, `Resource`
