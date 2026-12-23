---
title: "PageId"
description: "Names a page."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/page.rs"
generated: true
---

# PageId

```rust
use ae_gem_terrain::PageId;
```

Names a page.

## Fields

### level

`u8`

0 is the finest.

### x

`i64`

Pages of this level to the right of the sector at the origin.

### z

`i64`

Pages of this level towards the viewer.

## Functions

| Name | What it does |
|---|---|
| [`of_sector`](#of_sector) | The page that covers exactly this sector. |
| [`at`](#at) | The page of a level that a place is in. |
| [`size`](#size) | The length of a side, in metres. |
| [`corner_from`](#corner_from) | The way from the middle of a sector to the corner with the lowest x and z. |
| [`parent`](#parent) | The page of the next level that covers this one. |
| [`children`](#children) | The four pages of the level below on the same ground: by x, then by z. |

### of_sector

```rust
fn of_sector(sector: Sector) -> Self
```

The page that covers exactly this sector.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)

**Returns** `Self`

### at

```rust
fn at(position: Position, level: u8) -> Self
```

The page of a level that a place is in.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `level`: `u8`

**Returns** `Self`

### size

```rust
fn size(self) -> f32
```

The length of a side, in metres.

**Returns** `f32`

### corner_from

```rust
fn corner_from(self, sector: Sector) -> Vec3
```

The way from the middle of a sector to the corner with the lowest x and z.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)

**Returns** `Vec3`

### parent

```rust
fn parent(self) -> Option<Self>
```

The page of the next level that covers this one. None at the last level.

**Returns** `Option<Self>`

### children

```rust
fn children(self) -> Option<[Self; 4]>
```

The four pages of the level below on the same ground: by x, then by z. None at
level 0.

**Returns** `Option<[Self; 4]>`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `Ord`, `PartialEq`, `PartialOrd`
