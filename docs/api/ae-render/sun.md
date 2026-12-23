---
title: "Sun"
description: "The light of the sun and the sky."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/view.rs"
generated: true
---

# Sun

```rust
use astra_engine_client::prelude::*;
```

The light of the sun and the sky.

## Fields

### direction

`Vec3`

The direction from the ground to the sun. Its length does not matter.

### color

`[f32; 3]`

Linear red, green and blue.

### ambient

`[f32; 3]`

Light that comes from everywhere.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
