---
title: "Way"
description: "A road, a path or the bed of a river, for Sculptor::way."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/lay.rs"
generated: true
---

# Way

```rust
use ae_gem_terrain::Way;
```

A road, a path or the bed of a river, for [`Sculptor::way`](sculptor.md#way).

## Fields

### width

`f32`

How wide it is, in metres.

### side

`f32`

How far the ground beside it bends to meet it, in metres.

### steepest

`f32`

How much it goes up or down at most: the height over the length.

### depth

`f32`

How deep its middle is below its edges, in metres, for rivers.

### layer

`Option<usize>`

One of the [`LAYERS`](index.md#layers) that it is painted with, by its number.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
