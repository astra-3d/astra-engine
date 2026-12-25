---
title: "Asks"
description: "Asking for good places, for Me and for One of a crowd."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/places.rs"
generated: true
---

# Asks

```rust
use ae_gem_ai::Asks;
```

Asking for good places, for [`Me`](../ae-script/me.md) and for [`One`](../ae-script/one.md) of a crowd.

## What it needs

### best_place_by

```rust
fn best_place_by(
    &mut self,
    wanted: &Places,
    points: impl Fn(&Nearby) -> Option<f32>,
) -> Option<Position>
```

The same with points of your own for each place, in metres: fewer are better, and nothing
means that a place is not wanted.

**Parameters**

- `wanted`: [`&Places`](places.md)
- `points`: [`impl Fn(&Nearby) -> Option<f32>`](../ae-gem-navigation/nearby.md)

**Returns** [`Option<Position>`](../ae-world/position.md)

## What it has

### best_place

```rust
fn best_place(&mut self, wanted: &Places) -> Option<Position>
```

The best place that it can walk to, on the ground. Nothing if there is none, and also as
long as the ground is not known yet, which takes a few ticks at a new place. It is much
work, so ask about once in a second and not in every tick.

**Parameters**

- `wanted`: [`&Places`](places.md)

**Returns** [`Option<Position>`](../ae-world/position.md)
