---
title: "Brush"
description: "How paint is put on."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/paint.rs"
generated: true
---

# Brush

```rust
use ae_gem_material_client::Brush;
```

How paint is put on.

## Fields

### radius

`f32`

In metres.

### soft

`f32`

How much of it gets weaker towards the edge, from 0 to 1.

### strength

`f32`

How much of the way to full paint it goes at once, from 0 to 1.

### kind

`usize`

Which of the four kinds of paint, from 0 to 3.

### erases

`bool`

Takes paint away.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
