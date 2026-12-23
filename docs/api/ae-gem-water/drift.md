---
title: "Drift"
description: "How a floating thing moves."
kind: "component"
package: "ae-gem-water"
source: "gems/water/shared/src/floating.rs"
generated: true
---

# Drift

```rust
use ae_gem_water::Drift;
```

How a floating thing moves. Rules can change it.

## Fields

### velocity

`Vec3`

Metres per second.

### spin

`Vec3`

How it turns: the axis, as long as the radians per second.

### push

`Vec3`

What pushes it besides the water, such as an engine or sails, in newtons. It stays
until it is changed.

### turn

`Vec3`

What turns it besides the water, such as a rudder, in newton metres.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
