---
title: "Area"
description: "A rectangle of a map, seen from above."
kind: "struct"
package: "ae-gem-replication"
source: "gems/replication/shared/src/region.rs"
generated: true
---

# Area

```rust
use ae_gem_replication::Area;
```

A rectangle of a map, seen from above. Begin with [`EVERYWHERE`](area.md#everywhere) and cut
it into pieces, so that there are no gaps.

```rust
let middle = Position::default();
let (west, east) = Area::EVERYWHERE.cut_x(middle);
let (north_west, south_west) = west.cut_z(middle);
assert!(east.contains(middle) && !west.contains(middle));
```

## Constants

### EVERYWHERE

```rust
const EVERYWHERE: Self = _;
```

All of the map.

## Functions

### cut_x

```rust
fn cut_x(self, at: Position) -> (Self, Self)
```

What has a smaller x than this place, and the rest.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)

**Returns** `(Self, Self)`

### cut_z

```rust
fn cut_z(self, at: Position) -> (Self, Self)
```

What has a smaller z than this place, and the rest.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)

**Returns** `(Self, Self)`

### contains

```rust
fn contains(&self, at: Position) -> bool
```

Whether a place is in it. Height does not count.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)

**Returns** `bool`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
