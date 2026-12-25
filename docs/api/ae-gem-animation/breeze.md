---
title: "Breeze"
description: "The wind, for everything that swings."
kind: "resource"
package: "ae-gem-animation"
source: "gems/animation/shared/src/sway.rs"
generated: true
---

# Breeze

```rust
use ae_gem_animation::Breeze;
```

The wind, for everything that [swings](sway.md). Without this resource the air is still.

## Fields

### way

`Vec3`

Where it goes, in m/s.

### gusts

`f32`

How much it comes and goes, from 0 to 1.

## Functions

### at

```rust
fn at(&self, place: Position, now: f64) -> Vec3
```

The wind at a place and a time in seconds. Gusts go over the land with it.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `now`: `f64`

**Returns** `Vec3`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`, `Resource`
