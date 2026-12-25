---
title: "Spot"
description: "A place at something that somebody has for itself."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/uses.rs"
generated: true
---

# Spot

```rust
use ae_gem_ai::Spot;
```

A place at something that somebody has for itself.

## Fields

### thing

`Entity`

What it belongs to.

### number

`u16`

Which one of its places it is.

### place

[`Position`](../ae-world/position.md)

Where it is.

### turn

`Quat`

How somebody stands there.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
