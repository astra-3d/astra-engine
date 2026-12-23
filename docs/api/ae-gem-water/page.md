---
title: "Page"
description: "The bed of one sector."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/bed/mod.rs"
generated: true
---

# Page

```rust
use ae_gem_water::Page;
```

The bed of one sector.

## Functions

| Name | What it does |
|---|---|
| [`points`](#points) | All points, first along x and then along z, beginning at the lowest x and z: [`BED_SIDE`](index.md#bed_side) squared of them. |
| [`is_flat`](#is_flat) | Whether all points are the same, and [`points`](page.md#points) has only one. |
| [`is_same`](#is_same) | Whether both are copies of one page, without looking at the points. |
| [`contact`](#contact) | Fine ground heights, encoded like the first number of a [`BedPoint`](index.md#bedpoint). |

### points

```rust
fn points(&self) -> &[BedPoint]
```

All points, first along x and then along z, beginning at the lowest x and z:
[`BED_SIDE`](index.md#bed_side) squared of them. Or only one, if all are the same.

**Returns** [`&[BedPoint]`](index.md#bedpoint)

### is_flat

```rust
fn is_flat(&self) -> bool
```

Whether all points are the same, and [`points`](page.md#points) has only one.

**Returns** `bool`

### is_same

```rust
fn is_same(&self, other: &Self) -> bool
```

Whether both are copies of one page, without looking at the points.

**Parameters**

- `other`: `&Self`

**Returns** `bool`

### contact

```rust
fn contact(&self, tile: usize) -> Option<&[u16]>
```

Fine ground heights, encoded like the first number of a [`BedPoint`](index.md#bedpoint).
See [`Bed::fit_shore`](bed.md#fit_shore) for the layout.

**Parameters**

- `tile`: `usize`

**Returns** `Option<&[u16]>`

## Traits

`Clone`, `Debug`, `PartialEq`
