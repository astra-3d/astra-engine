---
title: "CellId"
description: "A square of ground with a power of two times 32 m on each side, up to 256 m."
kind: "struct"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/garden.rs"
generated: true
---

# CellId

```rust
use ae_gem_vegetation::CellId;
```

A square of ground with a power of two times 32 m on each side, up to 256 m.

## Fields

### size

`u8`

The length of its sides is 32 m, times two to the power of this.

### x

`i64`

Cells of this size to the right of the corner of the sector at the origin.

### z

`i64`

Cells of this size towards the viewer.

## Functions

### at

```rust
fn at(at: Position, size: u8) -> Self
```

The cell of this size that a place is in.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `size`: `u8`

**Returns** `Self`

### side

```rust
fn side(self) -> f32
```

The length of a side, in metres.

**Returns** `f32`

### sector

```rust
fn sector(self) -> Sector
```

The sector that it is in.

**Returns** [`Sector`](../ae-world/sector.md)

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `Ord`, `PartialEq`, `PartialOrd`
