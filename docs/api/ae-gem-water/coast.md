---
title: "Coast"
description: "What a wave that runs to the shore needs to know of a place."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/bed/mod.rs"
generated: true
---

# Coast

```rust
use ae_gem_water::Coast;
```

What a wave that runs to the shore needs to know of a place.

Waves follow a smooth parabola over the nine closest points. Near the waterline only
depth follows the detailed triangles when available. This keeps travel and slope smooth.

## Fields

### depth

`f32`

The depth of the water at rest. Negative on land.

### slope

`Vec2`

How the smoothed depth changes along x and z, in metres per metre.

### time

`f32`

The seconds to the shore, negative on land.

### towards

`Vec2`

The way to the shore, at most 1 long. Shorter far away from the shore, and 0 where no
wave runs to it.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
