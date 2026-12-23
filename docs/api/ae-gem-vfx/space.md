---
title: "Space"
description: "How the emitter follows an entity."
kind: "enum"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/controls.rs"
generated: true
---

# Space

```rust
use ae_gem_vfx::Space;
```

How the emitter follows an entity.

## Variants

### Local

Move all particles and history with the entity.

### World

Move the source. Particles already in flight stay in world space.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
