---
title: "Smooth"
description: "Draws an entity between its places in the last two ticks, so that what moves 20 times a second looks smooth at any frame rate."
kind: "component"
package: "ae-render"
source: "crates/ae-render/src/scene/smooth.rs"
generated: true
---

# Smooth

```rust
use astra_engine_client::prelude::*;
```

Draws an entity between its places in the last two ticks, so that what moves 20 times a
second looks smooth at any frame rate. It is shown up to one tick late.

For entities that rules move in ticks. What is moved or turned in frames is shown as it is, each
for itself: a camera that walks in ticks and looks around in frames does both smoothly.

Insert a new one to make the entity jump, for example when it is teleported.

## Functions

### seen

```rust
fn seen(&self, now: (Sector, Transform), fraction: f32) -> (Sector, Transform)
```

Where the entity is seen. `now` is its place, and `fraction` is how much of the time
to the next tick has passed.

**Parameters**

- `now`: [`(Sector, Transform)`](../ae-world/sector.md)
- `fraction`: `f32`

**Returns** [`(Sector, Transform)`](../ae-world/sector.md)

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`
