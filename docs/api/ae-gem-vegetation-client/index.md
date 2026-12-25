---
title: "ae-gem-vegetation-client"
description: "Draws the plants of ae-gem-vegetation around the camera."
source: "gems/vegetation/client"
generated: true
---

# ae-gem-vegetation-client

Draws the plants of a garden around the camera. See `ae-gem-vegetation` for what they are.

```rust
use ae_gem_vegetation_client::VegetationGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(VegetationGem::default());
```

Threads find out which plants stand in the cells around the camera, near ones first. No plant
is an entity: the renderer gets whole cells at once, and gives each plant fewer triangles the
further away it is. Plants get smaller towards the `reach` of their kind and
are gone there, so nobody sees a cell come or go.

## Network

Nothing here is sent. Every computer gets the same plants from the same files.

It also has everything of [ae-gem-vegetation](../ae-gem-vegetation/index.md).

## Structs

| Name | What it is |
|---|---|
| [`Vegetation`](vegetation.md) | The plants around the camera. |
| [`VegetationGem`](vegetationgem.md) | Draws plants around the camera. |
