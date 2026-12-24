---
title: "SolidLandGem"
description: "Makes land solid around everything with a Body, for servers and clients."
kind: "gem"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/solid.rs"
generated: true
---

# SolidLandGem

```rust
use ae_gem_terrain::SolidLandGem;
```

Makes land solid around everything with a [`Body`](../ae-gem-physics/body.md), for servers and clients. Add the gem of
`ae-gem-physics` too.

Things meet the triangles of level 0, which are those that are drawn close by. Pages of 256 m
are read ahead by a thread. A body that appears where there is no solid land yet waits for the
disk, usually less than a millisecond, and never falls through.

Outside of the land there is nothing to stand on. Rays only meet land that is solid by now;
for far ones there is [`Relief::cast`](relief.md#cast).

## Fields

### land

[`Option<Land>`](land.md)

The land. Without one, it is that of the scene, from its part [`LAND`](index.md#land).

### friction

`f32`

How much it holds on to what slides over it.

## Functions

### new

```rust
fn new(land: Land) -> Self
```

Land with ordinary friction.

**Parameters**

- `land`: [`Land`](land.md)

**Returns** `Self`

## Traits

`Clone`, `Debug`, `Default`, `Gem`
