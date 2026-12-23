---
title: "Viewpoint"
description: "From where a Player sees the world."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/server.rs"
generated: true
---

# Viewpoint

```rust
use ae_gem_replication::Viewpoint;
```

From where a [`Player`](player.md) sees the world. The game moves it.

## Fields

### position

[`Position`](../ae-world/position.md)

What is near this is updated more often.

### radius

`f32`

Entities appear within this distance, and disappear a tenth further away. Height does
not count.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
