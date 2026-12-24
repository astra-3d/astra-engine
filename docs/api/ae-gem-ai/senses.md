---
title: "Senses"
description: "What somebody can see and hear."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/sense.rs"
generated: true
---

# Senses

```rust
use ae_gem_ai::Senses;
```

What somebody can see and hear. It fills their [`Memory`](memory.md).

An entity that gets it also gets `Memory, Transform`.

## Fields

### sight

`f32`

How far it sees, in metres.

### angle

`f32`

How wide it sees, in degrees from the left to the right.

### near

`f32`

Whoever comes this near is noticed at once and from behind too, unless a wall is between.

### eyes

`f32`

How high its eyes are above its middle, in metres.

### doubt

`f32`

How many seconds it takes until it is sure of somebody who stands right before it. Far
away it takes up to three times as long.

### hearing

`f32`

How well it hears: 1 as usual, 0 for nothing.

### memory

`f32`

For how many seconds it remembers somebody whom it no longer notices.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
