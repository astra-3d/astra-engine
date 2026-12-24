---
title: "How"
description: "How one gets through a Passage."
kind: "enum"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/mark.rs"
generated: true
---

# How

```rust
use ae_gem_navigation::How;
```

How one gets through a [`Passage`](passage.md).

## Variants

### Jump

With a jump, up, down or over a gap.

### Drop

Over an edge, and then it falls.

### Climb

Straight up or down, on a ladder or a wall, and then over the edge.

### Door

Through something that has to open first. Whoever comes says [`Wanted`](wanted.md) to it, and waits
until nothing is in the way.

### Lift

On something that moves, such as a lift or a ferry. Whoever comes says [`Wanted`](wanted.md) to it,
gets on when it is there, and gets off at the other end.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
