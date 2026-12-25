---
title: "Finding a way"
description: "Characters that go somewhere by themselves, alone or by the thousand."
---

# Finding a way

A guard should walk through the door and not against the wall. The gem for that needs the one for physics:

```rust
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsGem).add_gem(NavigationGem);
```

There is nothing to prepare in the editor. Whatever has a **Collider** and does not move freely is in the way or can be walked on. The object that walks needs the parts **Character** and **Collider**.

## Going somewhere

`me.go_to` sends an object to a place, and `me.go_after` after another object. Both go on by themselves, so once is enough. It does no harm to say it again in every tick.

```rust
use ae_gem_navigation::Travels;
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
- Where to climb or ride, you tell them, as below. Jumps and drops they can [find by themselves](#jumps-without-marks).

## Jumps, ladders, doors and lifts

Put the part **Passage** on an empty object where the way begins, on the ground, and set where it ends. The editor draws the way. Both ends have to be where one can stand, so the end of a ladder is on the roof and not at its edge.

| How | |
|---|---|
| Jump | Over a gap, or up to something. It jumps exactly as far as it has to |
| Drop | Over an edge and down. Nobody comes back this way |
| Climb | Up or down a ladder. Those who come the other way wait beside it |
| Door | Waits until nothing is in the way any more, and tells the door that somebody is there |
| Lift | Waits for the lift, gets on, and gets off at the other end. A ferry works too |

A door or a lift is an object of its own, which you choose in the part. Its script hears `Wanted`:

```rust
use ae_gem_navigation::Wanted;
use astra_engine_client::prelude::*;

script! {
    /// A lift that comes to whoever waits for it.
    pub struct Lift {
        /// How fast it goes.
        speed: f32 = 2.0,
        to: f32,
    }
}

impl Script for Lift {
    fn start(&mut self, me: &mut Me) {
        self.to = me.position().y;
        me.listen(|lift: &mut Self, _, wanted: &Wanted| {
            // Its floor is 0.1 m above its middle.
            lift.to = (wanted.place - Position::default()).y - 0.1;
        });
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let place = me.position().with_y(self.to);
        me.move_towards(place, self.speed * me.delta());
    }
}
```

If something is locked, turn off **Open** in its passage, and they look for another way. `way.crossing()` of the component `Way` tells an animation that somebody climbs.

A player climbs with `me.climb(2.0)` from physics, said in every tick as long as they hold on. `me.fling(speed)` throws a character, by a hit or a trampoline.

## Where not to go

The part **Area** is a box in which nobody likes to be, such as mud, fire or a street. With **Longer** at 3, they go up to three times as far around it. A closed one is not entered at all, and whoever is in it when it closes leaves.

The part **Traveller** says what a character cannot do: dogs do not climb, and somebody who is not careful walks through mud. Without it, a character can do everything.

### Jumps without marks

Give a character the part **Traveller** and set how far it jumps, how high, and how deep it drops. Then it jumps over gaps and low walls, onto things and down from roofs, and nobody has to mark anything. It only does so where the whole way through the air is free, and if that is shorter than to walk around.

| Setting | A nimble person |
|---|---|
| Jumps far | 3 m |
| Jumps high | 1.2 m |
| Drops | 4 m |

All three count only for characters who have them, so others stay on the ground. On ledges narrower than 1 m some jumps are missed: put a **Passage** there. In a town with 400 houses this makes no difference to the time that 10,000 walkers need in a tick (9.2 ms on an Apple M4, `cargo bench -p ae-gem-navigation --bench habits`). Only when ground is measured for the first time, that takes about 0.3 ms more for each piece of 16 × 16 m.

## Through the air

Birds, drones and ghosts have the part **Flyer** and not **Character**. `me.go_to`, `me.go_after` and `me.patrol` work for them too, and so do the tasks of [behaviours](behaviour.md#behaviours-that-are-drawn). They fly around houses, over walls and through windows, and nobody has to prepare anything.

```rust
use ae_gem_navigation::Travels;
use astra_engine_client::prelude::*;

script! {
    /// Stays above the player.
    pub struct Drone {}
}

impl Script for Drone {
    fn fixed_update(&mut self, me: &mut Me) {
        if let Some(player) = me.find("Player")
            && let Some(place) = me.position_of(player)
        {
            me.go_to(place + Vec3::Y * 4.0, 7.0);
        }
    }
}
```

A flyer weighs nothing and stays where it is when it has nowhere to go. It keeps away from others and from characters, and can be pushed. A window has to be about twice as wide as the flyer. It goes around what lies still; what moves all the time it only bumps into. Areas do not count in the air.

## Things to do all the time

These are said in every `fixed_update`, or `crowd_update` for thousands, as long as they should go on:

```rust
use ae_gem_navigation::Habits;
use astra_engine_client::prelude::*;

script! {
    /// Walks its rounds, but runs when a monster is near.
    pub struct Farmer {
        rounds: Vec<Vec3> = vec![],
    }
}

impl Script for Farmer {
    fn fixed_update(&mut self, me: &mut Me) {
        let monster = me.find("Monster");
        if monster.is_none_or(|monster| me.flee(monster, 15.0, 5.0)) {
            me.patrol(&self.rounds, 1.5, 2.0);
        }
    }
}
```

| | |
|---|---|
| `me.patrol(&places, speed, rest)` | From one place to the next, with some seconds at each. It begins at the nearest |
| `me.wander(middle, radius, speed)` | Strolls about near a place |
| `me.flee(who, far, speed)` | Runs away, and out of corners. True once it is far enough |
| `me.keep_distance(who, near, far, speed)` | Follows and backs away, such as to shoot. True while it is between the two |
| `me.nearby(reach)` | All places to which it can walk, with how far that is, to choose one yourself |

## How much is possible

Everybody who goes to the same place shares the search for it. Measured on an Apple M4 in a town of 400 houses, with 60 ticks in a second, which leaves 16.7 ms for each:

| Characters | All after one | Each to a place of its own |
|---|---|---|
| 1,000 | 0.4 ms | 0.3 ms |
| 5,000 | 1.2 ms | 1.2 ms |
| 10,000 | 2.3 ms | 2.6 ms |

If 10,000 ask for places of their own in the same moment, it takes some seconds until the last one knows its way, so that no tick gets long. This is the time for finding ways. That for characters is on the page about [physics](physics.md#how-much-is-possible).

With habits, a whole tick with physics takes 9 to 10 ms for 10,000 who patrol or wander, 12 ms if all keep a distance, and 13.5 ms if all of them flee at once (`cargo bench -p ae-gem-navigation --bench habits`).
