---
title: "GraphError"
description: "Why a graph could not be used."
kind: "enum"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# GraphError

```rust
use ae_gem_animation::GraphError;
```

Why a graph could not be used.

## Variants

### Read

The file cannot be read.

- `Error`

### Text

The file is not a graph.

- `Error`

### Unknown

It names something that is not there: what it is, and the name.

- `&'static str`
- `String`

### Wrong

It cannot be played.

- `&'static str`

## Traits

`Debug`, `Display`, `Error`
