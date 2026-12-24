---
title: "Shows"
description: "What the picture shows."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/seamless.rs"
generated: true
---

# Shows

```rust
use astra_engine_client::render::Shows;
```

What the picture shows. Everything but [`Light`](shows.md#light) is for finding out how seamless
meshes are drawn; others are grey then.

## Variants

### Light

How the scene looks.

### Triangles

Each triangle in a colour of its own.

### Cells

Each cell in a colour of its own.

### Detail

How coarse each cell is: red has all triangles, blue has few.

### Moving

Orange where corners are on their way to another one.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`, `Resource`
