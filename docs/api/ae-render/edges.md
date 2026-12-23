---
title: "Edges"
description: "How the stairs of edges are smoothed."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/tone.rs"
generated: true
---

# Edges

```rust
use astra_engine_client::render::Edges;
```

How the stairs of edges are smoothed. This looks at the finished picture and its depth, and
never at an earlier one, so nothing can trail behind a movement. Pixels away from edges stay
exactly as they are.

## Variants

### Off

They stay.

### Fast

Only the outlines of things, followed for a few pixels. For small GPUs.

### Smooth

Also strong edges within a surface, such as those of foam. Lines are followed for 64
pixels, as they are nearly level at crests and at the horizon.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
