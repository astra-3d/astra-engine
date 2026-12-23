---
title: "Start"
description: "A request for a single effect at a fixed position."
kind: "struct"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/lib.rs"
generated: true
---

# Start

```rust
use ae_gem_vfx::Start;
```

A request for a single effect at a fixed position.

## Fields

### id

[`EffectId`](effectid.md)

Which asset to play.

### at

[`Position`](../ae-world/position.md)

Origin of the effect.

### tick

`u64`

The tick at which the effect is at time zero.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
