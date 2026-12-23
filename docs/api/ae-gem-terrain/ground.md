---
title: "Ground"
description: "Land around one sector."
kind: "trait"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/cook.rs"
generated: true
---

# Ground

```rust
use ae_gem_terrain::Ground;
```

Land around one sector.

Places are in metres from the corner of the [`Area`](area.md) with the lowest x and z. The same
place has to give the same answer whichever sector was asked for, or edges will not meet.

## What it needs

### height

```rust
fn height(&self, x: f64, z: f64) -> f32
```

The height in metres.

**Parameters**

- `x`: `f64`
- `z`: `f64`

**Returns** `f32`

### layers

```rust
fn layers(&self, x: f64, z: f64) -> [f32; 8]
```

How much there is of each of the [`LAYERS`](index.md#layers), from 0 to 1. The first four share the
ground, and each of the others lies on top of those before it.

**Parameters**

- `x`: `f64`
- `z`: `f64`

**Returns** `[f32; 8]`
