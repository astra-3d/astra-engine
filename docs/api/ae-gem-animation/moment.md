---
title: "Moment"
description: "A place in a movement with a name, such as where a foot comes down."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Moment

```rust
use ae_gem_animation::Moment;
```

A place in a movement with a name, such as where a foot comes down.

## Fields

### motion

`String`

The movement.

### at

`f32`

How much of it is done then, from 0 to 1.

### name

`String`

What scripts hear.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
