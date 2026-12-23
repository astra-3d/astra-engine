---
title: "Rule"
description: "Both sides choose priority and expiry from game data."
kind: "struct"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/network/mod.rs"
generated: true
---

# Rule

```rust
use ae_gem_vfx::Rule;
```

Both sides choose priority and expiry from game data.

## Fields

### id

[`EffectId`](effectid.md)

A checked asset known to the game.

### ticks

`u32`

Maximum lifetime in server ticks, from 1 to 3600.

### priority

`u8`

Local admission and drawing priority.

### lightning

`bool`

Enable a target only for lightning.

## Traits

`Clone`, `Copy`, `Debug`
