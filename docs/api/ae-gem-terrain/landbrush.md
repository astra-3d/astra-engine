---
title: "LandBrush"
description: "Where and how much something is changed."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/sculpt.rs"
generated: true
---

# LandBrush

```rust
use ae_gem_terrain::LandBrush;
```

Where and how much something is changed.

## Fields

### radius

`f32`

In metres.

### soft

`f32`

The part of the radius in which it gets weaker, from 0 to 1.

### falloff

[`Falloff`](falloff.md)

How it gets weaker there.

### strength

`f32`

How much one touch does, from 0 to 1.

### is_square

`bool`

A square along the axes, and not a circle.

### only

[`Option<Only>`](only.md)

Only this ground is changed. None means all of it.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
