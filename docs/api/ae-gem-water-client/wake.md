---
title: "Wake"
description: "Leaves a wake on the water: for ships, boats, swimmers and all that moves through it."
kind: "component"
package: "ae-gem-water-client"
source: "gems/water/client/src/wake.rs"
generated: true
---

# Wake

```rust
use ae_gem_water_client::Wake;
```

Leaves a wake on the water: for ships, boats, swimmers and all that moves through it.

It is only for the eye and does not move other ships.

An entity that gets it also gets `Trail`.

## Fields

### size

`[f32; 2]`

The length and width of the part that is in the water, in metres.

### bow

`f32`

Where the water parts, from the middle of the entity along its forward way.

### strength

`f32`

How strong the wake is. 1 is a ship with a full hull.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
