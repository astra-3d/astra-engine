---
title: "UsesThings"
description: "Using things in the world, for Me."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/uses.rs"
generated: true
---

# UsesThings

```rust
use ae_gem_ai::UsesThings;
```

Using things in the world, for [`Me`](../ae-script/me.md). The part **Something to use** says what they are for.

```rust
use ae_gem_ai::UsesThings;
use ae_gem_navigation::Travels;
use astra_engine::prelude::*;

script! {
    /// Sits down on the nearest bench that is free.
    struct Tired {}
}

impl Script for Tired {
    fn fixed_update(&mut self, me: &mut Me) {
        if let Some(spot) = me.seek("sit", 40.0) {
            me.go_to(spot.place.local, 1.4);
            if me.has_arrived() {
                me.set_rotation(spot.turn);
            }
        }
    }
}
```

## What it needs

### seek

```rust
fn seek(&mut self, what: &str, reach: f32) -> Option<Spot>
```

Wants a place at the nearest thing for a purpose, up to some metres away. It has to be
said in every tick, and from the next one on the place belongs to it. Nothing as long as
there is none.

**Parameters**

- `what`: `&str`
- `reach`: `f32`

**Returns** [`Option<Spot>`](spot.md)

### leave_spot

```rust
fn leave_spot(&mut self)
```

Leaves the place for others at once.

### users

```rust
fn users(&self) -> Vec<Entity>
```

Everybody who has a place at this object.

**Returns** `Vec<Entity>`
