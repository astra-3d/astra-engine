---
title: "Gait"
description: "Chooses between three movements by how fast the entity goes over the ground, and does them as fast as their feet have to be."
kind: "component"
package: "ae-gem-animation"
source: "gems/animation/shared/src/gait.rs"
generated: true
---

# Gait

```rust
use ae_gem_animation::Gait;
```

Chooses between three movements by how fast the entity goes over the ground, and does them as
fast as their feet have to be. What it does once goes on until its end.

An entity that gets it also gets `Goes`.

## Fields

### motions

`[Option<usize>; 3]`

The numbers of standing, walking and running in the [`Motions`](motions.md). Without
one of the last two it takes the other.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
