---
title: "RiverPoint"
description: "A point in the middle of a river."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/river.rs"
generated: true
---

# RiverPoint

```rust
use ae_gem_water::RiverPoint;
```

A point in the middle of a river.

## Fields

### place

`Vec3`

The surface of the water, in metres from the middle of the river's sector, and above 0.

### width

`f32`

From bank to bank, in metres.

### depth

`f32`

How deep it is in the middle, in metres.

### speed

`f32`

How fast the water flows in the middle where it is level, in metres per second. It gets
faster by itself where the river is steep.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
