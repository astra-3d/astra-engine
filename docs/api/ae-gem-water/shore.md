---
title: "Shore"
description: "How the sea reaches the shore at a place."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/bed/mod.rs"
generated: true
---

# Shore

```rust
use ae_gem_water::Shore;
```

How the sea reaches the shore at a place.

## Fields

### time

`f32`

How many seconds a wave takes from here to the shore. Waves in shallow water are as
fast as the root of gravity times depth. Breaking ones pile up water, which counts as
half a metre.

### towards

`Vec2`

The way to the shore, 1 long.

### near

`f32`

1 near the shore, and less from 300 m on, down to 0 at 600 m.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
