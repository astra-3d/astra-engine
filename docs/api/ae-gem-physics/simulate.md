---
title: "Simulate"
description: "The part of FixedUpdate in which bodies move."
kind: "systemset"
package: "ae-gem-physics"
source: "gems/physics/shared/src/lib.rs"
generated: true
---

# Simulate

```rust
use ae_gem_physics::Simulate;
```

The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which bodies move. What pushes them runs before it, and what
reacts to [touches](physics.md#touches) after it.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
