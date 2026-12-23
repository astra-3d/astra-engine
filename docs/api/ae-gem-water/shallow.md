---
title: "Shallow"
description: "What waves feel at a place."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/shallow.rs"
generated: true
---

# Shallow

```rust
use ae_gem_water::Shallow;
```

What waves feel at a place.

## Fields

### calm

`f32`

The depth that waves feel, in metres: never more than the real one, 0 at the shore, and
with slopes of at most [`STEEPEST`](index.md#steepest).

### slope

`[f32; 2]`

How `calm` changes along x and z, in metres per metre.

### reach

`f32`

The length of the longest waves that the water has room for, divided by 2π.

## Constants

### DEEP

```rust
const DEEP: Self = _;
```

The open sea far from any coast.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
