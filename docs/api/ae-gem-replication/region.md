---
title: "Region"
description: "Makes this world a region of a map."
kind: "resource"
package: "ae-gem-replication"
source: "gems/replication/shared/src/region.rs"
generated: true
---

# Region

```rust
use ae_gem_replication::Region;
```

Makes this world a region of a map. Needs a world of [`Worlds`](../ae-gem-net/worlds.md).

Players see over the border. Their characters go to the neighbour when they are 8 m
behind it, and so do entities with [`Roams`](roams.md). Nobody notices, but a few things are
up to the game:

- Rules only find the entities of their own region. So nothing can hit, push or take what
  is on the other side.
- What blocks characters near a border has to be there in both regions.
- An entity without a place, such as the score, belongs into one region only. Everyone on
  the map sees it.
- All regions replicate the same components and have the same tick rate.

## Functions

### new

```rust
fn new(map: &Map, area: Area) -> Self
```

A part of a map. Those of one map must not overlap.

**Parameters**

- `map`: [`&Map`](map.md)
- `area`: [`Area`](area.md)

**Returns** `Self`

### area

```rust
fn area(&self) -> Area
```

The part of the map that it has.

**Returns** [`Area`](area.md)

## Traits

`Component`, `Drop`, `Resource`
