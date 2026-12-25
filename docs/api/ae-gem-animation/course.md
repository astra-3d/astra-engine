---
title: "Course"
description: "What a value is in the course of a movement."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Course

```rust
use ae_gem_animation::Course;
```

What a value is in the course of a movement. The value goes over softly with the movement,
and is what scripts have set, or as in the beginning, while no movement says anything.

## Fields

### motion

`String`

The movement.

### value

`String`

The value.

### keys

[`Vec<Key<f32>>`](key.md)

What it is when so much of the movement is done, from 0 to 1.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
