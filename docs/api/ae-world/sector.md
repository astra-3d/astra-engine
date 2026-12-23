---
title: "Sector"
description: "The square of the world that an entity is in."
kind: "component"
package: "ae-world"
source: "crates/ae-world/src/sector.rs"
generated: true
---

# Sector

```rust
use astra_engine::prelude::*;
```

The square of the world that an entity is in. Its [`Transform`](transform.md) is relative to the
middle of the sector, at height 0.

So numbers stay small, and places are exact to 0.03 mm however far away they are. The
[`WorldGem`](worldgem.md) moves entities that leave their sector to the next one after each tick.

## Fields

### x

`i32`

Sectors to the right of the middle of the world.

### z

`i32`

Sectors towards the viewer.

## Constants

### ORIGIN

```rust
const ORIGIN: Self = _;
```

The sector in the middle of the world.

## Functions

### new

```rust
const fn new(x: i32, z: i32) -> Self
```

The sector at these coordinates.

**Parameters**

- `x`: `i32`
- `z`: `i32`

**Returns** `Self`

### way_from

```rust
fn way_from(self, other: Self) -> Vec3
```

The way from the middle of `other` to the middle of this one, in metres. Exact up to
17 million kilometres.

**Parameters**

- `other`: `Self`

**Returns** `Vec3`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `Ord`, `PartialEq`, `PartialOrd`
