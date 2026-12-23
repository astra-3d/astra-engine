---
title: "Detail"
description: "How close to each other the points of a lake are."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/mesh.rs"
generated: true
---

# Detail

```rust
use ae_gem_water::Detail;
```

How close to each other the points of a lake are.

## Fields

### finest

`f32`

At the bank, in metres. The nearest power of two is taken.

### coarsest

`f32`

In the middle, in metres.

### most

`usize`

If there would be more points than this, both are doubled until there are not.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
