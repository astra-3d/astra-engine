---
title: "Finding a way"
description: "Characters that go somewhere by themselves, alone or by the thousand."
---

# Finding a way

A guard should walk through the door and not against the wall. The gem for that needs the one for physics:

```rust
use ae_gem_navigation_client::NavigationClientGem;
use ae_gem_physics_client::PhysicsClientGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsClientGem).add_gem(NavigationClientGem);
```

There is nothing to prepare in the editor. Whatever has a **Collider** and does not move freely is in the way or can be walked on. The object that walks needs the parts **Character** and **Collider**.

## Going somewhere

`me.go_to` sends an object to a place, and `me.go_after` after another object. Both go on by themselves, so once is enough. It does no harm to say it again in every tick.

```rust
use ae_gem_navigation_client::Travels;
use astra_engine_client::prelude::*;

script! {
    /// Walks from one place to the next, and runs after the player who comes near.
    pub struct Guard {
        /// The places, one after the other.
        rounds: Vec<Vec3> = vec![],
        next: usize,
    }
}

impl Script for Guard {
    fn fixed_update(&mut self, me: &mut Me) {
        if let Some(player) = me.find("Player")
            && me.distance_to(player) < 6.0
        {
            me.go_after(player, 3.6);
            return;
        }
        if me.has_arrived() {
            self.next = (self.next + 1) % self.rounds.len().max(1);
        }
        if let Some(place) = self.rounds.get(self.next) {
            me.go_to(*place, 1.5);
        }
    }
}
```

`me.stop_going()` stops it. To steer it by hand again, stop it first: as long as it has somewhere to go, `me.go` from physics is overruled.

## How it goes

`me.has_arrived()` is all that most scripts need. `me.going()` tells more:

| `Going::` | |
|---|---|
| `Looking` | It still looks for a way. This takes a few ticks, and longer if it is far |
| `Walking` | It walks |
| `There` | It has arrived. If many go to the same place, those around the first ones are there too |
| `NoWay` | It cannot get there. It looks again every second, for example if a door opens |

## What it knows

- Steps and slopes are as high and steep as the **Character** can walk. A door has to be a little wider than the object.
- If something is moved, comes or goes, the ways change as soon as it lies still.
- They go round each other, and wait where it is narrow.
- Nobody jumps, or lets themselves fall from a ledge. Lifts are no way up.

## How much is possible

Everybody who goes to the same place shares the search for it. Measured on an Apple M4 in a town of 400 houses, with 60 ticks in a second, which leaves 16.7 ms for each:

| Characters | All after one | Each to a place of its own |
|---|---|---|
| 1,000 | 0.4 ms | 0.3 ms |
| 5,000 | 1.2 ms | 1.2 ms |
| 10,000 | 2.3 ms | 2.6 ms |

If 10,000 ask for places of their own in the same moment, it takes some seconds until the last one knows its way, so that no tick gets long. This is the time for finding ways. That for characters is on the page about [physics](physics.md#how-much-is-possible).
