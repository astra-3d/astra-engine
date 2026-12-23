---
title: "Area"
description: "A rectangle of sectors."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/cook.rs"
generated: true
---

# Area

```rust
use ae_gem_terrain::Area;
```

A rectangle of sectors.

## Fields

### first

[`Sector`](../ae-world/sector.md)

The one with the lowest coordinates.

### size

`[u32; 2]`

How many there are along x and z.

## Functions

### sectors

```rust
fn sectors(self) -> impl Iterator<Item = Sector>
```

The sectors in it.

**Returns** [`impl Iterator<Item = Sector>`](../ae-world/sector.md)

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
