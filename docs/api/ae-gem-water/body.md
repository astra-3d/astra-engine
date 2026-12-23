---
title: "Body"
description: "A lake or a river."
kind: "enum"
package: "ae-gem-water"
source: "gems/water/shared/src/bodies.rs"
generated: true
---

# Body

```rust
use ae_gem_water::Body;
```

A lake or a river.

## Variants

### Lake

Water that stands.

- [`Lake`](lake.md)

### River

Water that flows.

- [`River`](river.md)

## Functions

### sector

```rust
fn sector(&self) -> Sector
```

The sector whose middle its points are given from.

**Returns** [`Sector`](../ae-world/sector.md)

### bounds

```rust
fn bounds(&self) -> [[f32; 2]; 2]
```

The lowest and the highest x and z that it reaches, from the middle of its sector.

**Returns** `[[f32; 2]; 2]`

### sectors

```rust
fn sectors(&self) -> impl Iterator<Item = Sector>
```

The sectors that it reaches into.

**Returns** [`impl Iterator<Item = Sector>`](../ae-world/sector.md)

## Traits

`Clone`, `Debug`, `From`, `PartialEq`
