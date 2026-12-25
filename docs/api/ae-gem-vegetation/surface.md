---
title: "Surface"
description: "What is at a place, for Onto::Any."
kind: "enum"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/gardener.rs"
generated: true
---

# Surface

```rust
use ae_gem_vegetation::Surface;
```

What is at a place, for [`Onto::Any`](onto.md#any).

## Variants

### Land

The land. Plants follow it when it is shaped later.

### Other

Something else.

- `y`: `f32`. How high it is there
- `up`: `Vec3`. Where it looks

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
