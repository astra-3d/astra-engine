---
title: "VegetationGem"
description: "Draws plants around the camera."
kind: "gem"
package: "ae-gem-vegetation-client"
source: "gems/vegetation/client/src/lib.rs"
generated: true
---

# VegetationGem

```rust
use ae_gem_vegetation_client::VegetationGem;
```

Draws plants around the camera.

## Fields

### garden

[`Option<Garden>`](../ae-gem-vegetation/garden.md)

The plants. Without any, they are those of the scene, from its part `PLANTS`.

## Functions

### new

```rust
fn new(garden: Garden) -> Self
```

Plants that are there from the beginning. Their models are looked for in the folder of the
scene, or the current one without a scene.

**Parameters**

- `garden`: [`Garden`](../ae-gem-vegetation/garden.md)

**Returns** `Self`

## Traits

`Clone`, `Debug`, `Default`, `Gem`
