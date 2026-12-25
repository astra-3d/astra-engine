---
title: "TerrainGem"
description: "Draws land around the camera."
kind: "gem"
package: "ae-gem-terrain-client"
source: "gems/terrain/client/src/lib.rs"
generated: true
---

# TerrainGem

```rust
use ae_gem_terrain_client::TerrainGem;
```

Draws land around the camera.

## Fields

### land

[`Option<Land>`](../ae-gem-terrain/land.md)

The land. Without one, it is that of the scene, from its part `LAND`.

### colors

`[[f32; 3]; 8]`

The colour of each of the `LAYERS`: linear red, green and blue.

## Functions

### new

```rust
fn new(land: Land) -> Self
```

Land in natural colours.

**Parameters**

- `land`: [`Land`](../ae-gem-terrain/land.md)

**Returns** `Self`

## Traits

`Clone`, `Debug`, `Default`, `Gem`
