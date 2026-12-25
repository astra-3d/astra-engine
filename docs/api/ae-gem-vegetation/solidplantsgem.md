---
title: "SolidPlantsGem"
description: "Makes plants solid around everything with a Body, for servers and clients."
kind: "gem"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/solid.rs"
generated: true
---

# SolidPlantsGem

```rust
use ae_gem_vegetation::SolidPlantsGem;
```

Makes plants solid around everything with a [`Body`](../ae-gem-physics/body.md), for servers and clients. Add the gem of
`ae-gem-physics` too.

Only kinds with a [`solid`](plantkind.md#solid) trunk count. Each trunk near a body is an upright
cylinder on an entity with [`SolidPlant`](solidplant.md). Rays only meet those that are there by now.

## Fields

### garden

[`Option<Garden>`](garden.md)

The plants. Without any, they are those of the scene, from its part [`PLANTS`](index.md#plants).

## Traits

`Clone`, `Debug`, `Default`, `Gem`
