---
title: "VfxViewport"
description: "Override the window dimensions for off-screen playback."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/budget.rs"
generated: true
---

# VfxViewport

```rust
use ae_gem_vfx_client::VfxViewport;
```

Override the window dimensions for off-screen playback. Use physical pixels
and update this before Render when the off-screen target changes.

## Fields

### 0

`[u32; 2]`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Resource`
