---
title: "VfxStats"
description: "Frame counters."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/lib.rs"
generated: true
---

# VfxStats

```rust
use ae_gem_vfx_client::VfxStats;
```

Frame counters. The GPU never has to return a count to the CPU.

## Fields

### culled

`u32`

Requests outside the wake margin. They hold no pool pages.

### warming

`u32`

Instances reconstructing the live interval before drawing.

### visible

`u32`

Instances with a nonzero draw weight, before clipping individual particles.

### reduced

`u32`

Instances with reduced or zero detail.

### running

`u32`

Number of instances in the simulation.

### points

`u32`

Candidate particles, including shorter-lived particles.

### pieces

`u32`

Pieces of lightning.

### dropped

`u32`

Requests dropped this frame.

### groups

`u32`

Draw ranges after filtering. Each range holds up to 64 pieces.

### dispatches

`u32`

Number of compute dispatches including catch-up.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
