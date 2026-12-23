---
title: "VfxLights"
description: "Local fill lights for effects that use scene light."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/lights.rs"
generated: true
---

# VfxLights

```rust
use ae_gem_vfx_client::VfxLights;
```

Local fill lights for effects that use [scene light](vfxasset.md#lit).
Lights stay in the list until the game clears it.

## Functions

### clear

```rust
fn clear(&mut self)
```

Remove all lights.

### add

```rust
fn add(&mut self, at: Position, radius: f32, rgb: [f32; 3]) -> bool
```

Add a light within 0.01 to 4096 metres of its centre, with linear RGB in 0..=64.
Reject invalid inputs and more than four lights.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `rgb`: `[f32; 3]`

**Returns** `bool`

## Traits

`Component`, `Default`, `Resource`
