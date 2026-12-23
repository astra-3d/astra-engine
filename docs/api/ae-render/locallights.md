---
title: "LocalLights"
description: "The lamps of a frame on the GPU, for passes that shade something."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/lights/mod.rs"
generated: true
---

# LocalLights

```rust
use astra_engine_client::render::LocalLights;
```

The lamps of a frame on the GPU, for passes that shade something.

The pass [`CULL_PASS`](index.md#cull_pass) fills it, so a pass that uses it runs after that
one, as everything does that runs after [`OPAQUE_PASS`](index.md#opaque_pass).

## Constants

### MOST

```rust
const MOST: usize = 512;
```

A picture is never made with more lamps than this. If there are more in view, those that
matter least for the picture are left out. The next ones are darker, so none comes or
goes at once.

### GROUP

```rust
const GROUP: u32 = 3;
```

The number of the bind group, in all shaders with [`LIGHTS_WGSL`](index.md#lights_wgsl).

## Functions

| Name | What it does |
|---|---|
| [`count`](#count) | How many lamps light this picture. |
| [`layout`](#layout) | The layout of the [`group`](locallights.md#group), for fragment and compute shaders. |
| [`group`](#group) | The bind group for the place [`GROUP`](locallights.md#group). |
| [`bytes_sent`](#bytes_sent) | Bytes sent to the GPU so far. |

### count

```rust
fn count(&self) -> u32
```

How many lamps light this picture. While it is 0, use the pipeline without lamps.

**Returns** `u32`

### layout

```rust
fn layout(&self) -> &BindGroupLayout
```

The layout of the [`group`](locallights.md#group), for fragment and compute shaders.

**Returns** `&BindGroupLayout`

### group

```rust
fn group(&self) -> &BindGroup
```

The bind group for the place [`GROUP`](locallights.md#group). It stays the same one.

**Returns** `&BindGroup`

### bytes_sent

```rust
fn bytes_sent(&self) -> u64
```

Bytes sent to the GPU so far.

**Returns** `u64`

## Traits

`Component`, `Resource`
