---
title: "Collision"
description: "What an object has met."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/touch.rs"
generated: true
---

# Collision

```rust
use astra_engine_client::prelude::*;
```

What an object has met.

## Fields

### other

`Entity`

The other object. If its collider belongs to the body of an object above it, it is that
one.

### part

`Entity`

The object with the collider that was met.

### place

[`Position`](../ae-world/position.md)

Where.

### normal

`Vec3`

The way out of the other one.

### speed

`f32`

How fast they moved towards each other, in m/s.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
