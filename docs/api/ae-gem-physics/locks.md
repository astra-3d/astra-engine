---
title: "Locks"
description: "Axes of the world along and around which a free body does not move."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Locks

```rust
use ae_gem_physics::Locks;
```

Axes of the world along and around which a free body does not move.

## Fields

### walk

`[bool; 3]`

It does not move along x, y or z.

### turn

`[bool; 3]`

It does not turn around x, y or z.

## Constants

### UPRIGHT

```rust
const UPRIGHT: Self = _;
```

It never falls over, like a person.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
