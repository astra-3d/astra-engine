---
title: "Watched"
description: "On an entity of which somebody wants to know whether it is in the picture."
kind: "component"
package: "ae-look"
source: "crates/ae-look/src/watch.rs"
generated: true
---

# Watched

```rust
use astra_engine::look::Watched;
```

On an entity of which somebody wants to know whether it is in the picture. The renderer
answers in each frame, for its own mesh and not for what is inside of it.

## Fields

### is_seen

`bool`

Whether any part of it may be in the picture. It changes only when that does.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
