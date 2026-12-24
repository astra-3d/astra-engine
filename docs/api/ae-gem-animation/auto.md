---
title: "Auto"
description: "Values that nobody has to set."
kind: "enum"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Auto

```rust
use ae_gem_animation::Auto;
```

Values that nobody has to set.

## Variants

### Speed

How fast it goes over the ground, in metres per second.

### Ahead

How fast it goes to where it looks, less than 0 for backwards.

### Aside

How fast it goes to its right.

### Climb

How fast it goes up.

### Turn

How fast it turns to its left, in degrees per second.

## Constants

### ALL

```rust
const ALL: [Self; 5] = _;
```

All of them.

## Functions

### name

```rust
const fn name(self) -> &'static str
```

Its name in a graph.

**Returns** `&'static str`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
