---
title: "ae-world"
description: "Places in the worlds of Astra Engine."
source: "crates/ae-world"
generated: true
---

# ae-world

In games it is `astra_engine::world`.

Places in the world.

## Owns

[`Transform`](transform.md) and [`Sector`](sector.md), which together are the place of an entity, and
[`Position`](position.md), the same as one value. Streaming, a spatial index and hierarchies follow.

## Does not own

Drawing. A server uses this crate too.

## Axes and units

Metres. The y axis points up, x to the right and z towards the viewer, as in glTF, so
something that faces forward looks along negative z.

## Structs

| Name | What it is |
|---|---|
| [`Position`](position.md) | A place in the world: a sector, and a place relative to its middle. |
| [`Sector`](sector.md) | The square of the world that an entity is in. |
| [`Settle`](settle.md) | The part of [`FixedLast`](../ae-app/fixedlast.md) in which entities change sector. |
| [`Transform`](transform.md) | Where an entity is in its [`Sector`](sector.md), how it is turned and how large it is. |
| [`WorldGem`](worldgem.md) | Keeps entities in the sector they are in. |

## Constants

### SECTOR_SIZE

```rust
const SECTOR_SIZE: f32 = 1024.0;
```

The length of a side of a sector, in metres.
