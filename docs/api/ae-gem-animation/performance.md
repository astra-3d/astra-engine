---
title: "Performance"
description: "What somebody does at a moment, see perform."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/perform.rs"
generated: true
---

# Performance

```rust
use ae_gem_animation::Performance;
```

What somebody does at a moment, see [`perform`](index.md#perform).

## Fields

### motion

`&'a str`

The name of the movement.

### at

`f32`

How many seconds ago it began.

### speed

`f32`

How fast it is.

### fade

`f32`

It takes so many seconds to go over to it.

### repeats

`bool`

It begins again at its end.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
