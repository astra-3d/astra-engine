---
title: "Detail"
description: "Which versions with fewer triangles (LODs) a Model is drawn with when it is small in the picture."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/scene/detail.rs"
generated: true
---

# Detail

```rust
use astra_engine_client::prelude::*;
```

Which versions with fewer triangles (LODs) a [`Model`](model.md) is drawn with when it is
small in the picture.

## Variants

### Auto

Those in its file, and if there are none, the engine makes them.

### Own

Only those in its file.

### Made

The engine makes them, whatever is in the file.

### Full

None. All triangles are drawn at any distance.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
