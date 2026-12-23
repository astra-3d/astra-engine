---
title: "Picture"
description: "A finished picture, four bytes per pixel, row by row from the top left."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/picture.rs"
generated: true
---

# Picture

```rust
use astra_engine_client::render::Picture;
```

A finished picture, four bytes per pixel, row by row from the top left.

## Fields

### size

`[u32; 2]`

Width and height in pixels.

### pixels

`Vec<[u8; 4]>`

The channels in the order of [`Picture::FORMAT`](picture.md#format).

## Constants

### FORMAT

```rust
const FORMAT: TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
```

The screen format of a graph that draws pictures.

## Functions

| Name | What it does |
|---|---|
| [`set_up`](#set_up) | Makes an application draw pictures instead of to a window, with `gpu`. |
| [`take`](#take) | Draws a frame of an application that was [set up](picture.md#set_up) for it. |
| [`save`](#save) | Writes it to a PNG file. |
| [`draw`](#draw) | Draws one frame of `graph`, waits for the GPU and reads the result. |
| [`at`](#at) | The pixel at a place counted from the top left. |

### set_up

```rust
fn set_up(app: &mut App, gpu: &Gpu)
```

Makes an application draw pictures instead of to a window, with `gpu`. Does what
the gem for a window does when that opens.

#### Panics

If the gems of the application do not fit together.

**Parameters**

- `app`: [`&mut App`](../ae-app/app.md)
- `gpu`: [`&Gpu`](gpu.md)

### take

```rust
fn take(app: &mut App, size: [u32; 2]) -> Self
```

Draws a frame of an application that was [set up](picture.md#set_up) for it.

#### Panics

Like [`draw`](picture.md#draw).

**Parameters**

- `app`: [`&mut App`](../ae-app/app.md)
- `size`: `[u32; 2]`

**Returns** `Self`

### save

```rust
fn save(&self, path: impl AsRef<Path>) -> Result<()>
```

Writes it to a PNG file. Where nothing was drawn, the file is black.

#### Errors

If the file cannot be written.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** `Result<()>`

### draw

```rust
fn draw(graph: &mut RenderGraph, world: &World, gpu: &Gpu, size: [u32; 2]) -> Self
```

Draws one frame of `graph`, waits for the GPU and reads the result.

#### Panics

If the graph has another screen format than [`Picture::FORMAT`](picture.md#format), its passes do not
fit together, or the GPU fails.

**Parameters**

- `graph`: [`&mut RenderGraph`](rendergraph.md)
- `world`: `&World`
- `gpu`: [`&Gpu`](gpu.md)
- `size`: `[u32; 2]`

**Returns** `Self`

### at

```rust
fn at(&self, x: u32, y: u32) -> [u8; 4]
```

The pixel at a place counted from the top left.

**Parameters**

- `x`: `u32`
- `y`: `u32`

**Returns** `[u8; 4]`

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
