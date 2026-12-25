---
title: "Press"
description: "How a Stamp is put on land."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/lay.rs"
generated: true
---

# Press

```rust
use ae_gem_terrain::Press;
```

How a [`Stamp`](stamp.md) is put on land.

## Fields

### height

`f32`

How high its highest place gets, in metres. Less than 0 presses it into the ground.

### turn

`f32`

How far it is turned, in radians.

### is_mirrored

`bool`

Left and right change places.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
