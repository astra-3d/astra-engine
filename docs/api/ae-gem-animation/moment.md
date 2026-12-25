---
title: "Moment"
description: "A place in a movement with a name, such as where a foot comes down, or a time from one place to another, such as while a sword can hurt."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Moment

```rust
use ae_gem_animation::Moment;
```

A place in a movement with a name, such as where a foot comes down, or a time from one place
to another, such as while a sword can hurt.

## Fields

### motion

`String`

The movement.

### at

`f32`

How much of it is done then, from 0 to 1.

### until

`Option<f32>`

Where it ends, if it goes on for a while.

### name

`String`

What scripts hear.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
