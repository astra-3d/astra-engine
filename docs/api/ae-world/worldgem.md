---
title: "WorldGem"
description: "Keeps entities in the sector they are in."
kind: "gem"
package: "ae-world"
source: "crates/ae-world/src/sector.rs"
generated: true
---

# WorldGem

```rust
use astra_engine::prelude::*;
```

Keeps entities in the sector they are in. Every application whose entities move far
needs it, on the server too.

Building it twice does no harm, so other gems can build it as a part of themselves.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Gem`
