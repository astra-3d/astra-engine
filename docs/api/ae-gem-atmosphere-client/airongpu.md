---
title: "AirOnGpu"
description: "What this gem computes for each frame, for passes of other gems."
kind: "resource"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/draw.rs"
generated: true
---

# AirOnGpu

```rust
use ae_gem_atmosphere_client::AirOnGpu;
```

What this gem computes for each frame, for passes of other gems. They run after the pass
[`AIR_PASS`](index.md#air_pass) and read it with [`AIR_WGSL`](index.md#air_wgsl).

## Fields

### layout

`BindGroupLayout`

For bind group 0 of pipelines. Fragment and compute shaders can read it.

### group

`BindGroup`

Bind group 0.

## Functions

### below

```rust
fn below(&self, world: &World, gpu: &Gpu, eye: Position, overcast: f32) -> &BindGroup
```

The same as [`group`](airongpu.md#group) for another eye, which may be under the ground, and
with this much of the sky hidden. What is made for the camera, such as the haze, is not
for that eye, but all formulas are. Only this group can be bound while
[`SkyCover::map`](skycover.md#map) is written. There is one such eye in each frame.

**Parameters**

- `world`: `&World`
- `gpu`: [`&Gpu`](../ae-render/gpu.md)
- `eye`: [`Position`](../ae-world/position.md)
- `overcast`: `f32`

**Returns** `&BindGroup`

## Traits

`Component`, `Resource`
