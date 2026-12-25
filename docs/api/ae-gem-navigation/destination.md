---
title: "Destination"
description: "Where a Trip leads."
kind: "enum"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/lib.rs"
generated: true
---

# Destination

```rust
use ae_gem_navigation::Destination;
```

Where a [`Trip`](trip.md) leads.

## Variants

### Place

A place on the ground, or in the air for a [`Flyer`](flyer.md).

- [`Position`](../ae-world/position.md)

### Entity

Another entity, wherever it goes.

- `Entity`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
