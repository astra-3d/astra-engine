---
title: "Sea"
description: "How the sea is meant to be."
kind: "resource"
package: "ae-gem-water"
source: "gems/water/shared/src/sea.rs"
generated: true
---

# Sea

```rust
use ae_gem_water::Sea;
```

How the sea is meant to be.

## Fields

### wind

`[f32; 2]`

Where the wind blows to, along x and z, in metres per second. 3 is calm, 10 is fresh,
and 22 is a storm.

### fetch

`f32`

Over how many kilometres of water the wind has blown. More makes longer and higher
waves. A bay has 10, an ocean 500.

### level

`f32`

The height of the water without waves, in metres.

### sharpness

`f32`

How sharp the crests are, from 0 for round ones to 1.

## Functions

### spectrum

```rust
fn spectrum(&self) -> Option<Spectrum>
```

The waves that this wind makes, or `None` if it is too weak or not a number.

**Returns** [`Option<Spectrum>`](spectrum.md)

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
