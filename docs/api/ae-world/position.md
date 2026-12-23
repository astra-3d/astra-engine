---
title: "Position"
description: "A place in the world: a sector, and a place relative to its middle."
kind: "struct"
package: "ae-world"
source: "crates/ae-world/src/sector.rs"
generated: true
---

# Position

```rust
use astra_engine::prelude::*;
```

A place in the world: a sector, and a place relative to its middle.

Subtract two to get the way between them. There is no conversion to one large vector on
purpose, because that would lose precision far from the middle of the world.

## Fields

### sector

[`Sector`](sector.md)

The sector.

### local

`Vec3`

Metres from the middle of the sector.

## Functions

### new

```rust
fn new(sector: Sector, local: Vec3) -> Self
```

The place `local` metres from the middle of `sector`, given by the sector it is
really in.

**Parameters**

- `sector`: [`Sector`](sector.md)
- `local`: `Vec3`

**Returns** `Self`

## Traits

`Add`, `Clone`, `Copy`, `Debug`, `Default`, `PartialEq`, `Sub`
