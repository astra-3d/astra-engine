---
title: "VfxBudget"
description: "Soft limits for the submitted scene."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/budget.rs"
generated: true
---

# VfxBudget

```rust
use ae_gem_vfx_client::VfxBudget;
```

Soft limits for the submitted scene. The fixed GPU pools remain the hard limits.

## Functions

### new

```rust
fn new(primitives: u32, screens: f32) -> Option<Self>
```

Count each point, trail segment or bolt piece once. One screen means
as many covered pixels as the picture has, counting overlap.

**Parameters**

- `primitives`: `u32`
- `screens`: `f32`

**Returns** `Option<Self>`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
