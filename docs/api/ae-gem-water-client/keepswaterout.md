---
title: "KeepsWaterOut"
description: "Keeps water out of a boat that is open at the top."
kind: "component"
package: "ae-gem-water-client"
source: "gems/water/client/src/wake.rs"
generated: true
---

# KeepsWaterOut

```rust
use ae_gem_water_client::KeepsWaterOut;
```

Keeps water out of a boat that is open at the top.

The outline is the edge of the hull, as seen from above and relative to the entity. It must
not turn inwards. Water that is higher still comes over the edge.

## Fields

### outline

`Vec<Vec3>`

The corners of the edge, in order.

## Traits

`Clone`, `Component`, `Debug`, `Default`, `PartialEq`
