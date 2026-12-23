---
title: "OwnLook"
description: "How a lake or a river looks, if it is not as WaterLook says."
kind: "component"
package: "ae-gem-water-client"
source: "gems/water/client/src/lib.rs"
generated: true
---

# OwnLook

```rust
use ae_gem_water_client::OwnLook;
```

How a lake or a river looks, if it is not as [`WaterLook`](waterlook.md) says. For the entity that has the
[`Lake`](../ae-gem-water/lake.md) or the [`River`](../ae-gem-water/river.md).

`see_through`, `foam_amount` and what is behind it are always those of the resource.
`spray` applies only to the sea.

## Fields

### 0

[`WaterLook`](waterlook.md)

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
