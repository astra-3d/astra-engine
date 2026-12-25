---
title: "ae-gem-navigation"
description: "A gem that finds ways round walls and lets thousands walk them, on servers too."
source: "gems/navigation/shared"
generated: true
---

# ae-gem-navigation

Finds ways round walls, up stairs and through doors, and lets thousands walk them without
running into each other.

Give a [`Character`](../ae-gem-physics/character.md) a [`Trip`](trip.md), and it goes there. [`Way`](way.md) tells how that goes.

```rust
use ae_gem_navigation::{NavigationGem, Trip, Way};
use ae_gem_physics::{Character, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsGem).add_gem(NavigationGem);
let mut put = |size: Vec3, place: Vec3| {
    let form = Collider::new(Shape::Box(size));
    app.world_mut().spawn((form, Transform::at(place)));
};
put(Vec3::new(40.0, 1.0, 40.0), Vec3::Y * -0.5);
put(Vec3::new(1.0, 3.0, 12.0), Vec3::Y * 1.5);
// The wall is between the two.
let goal = Position::default() + Vec3::X * 5.0;
let walker = (Character::default(), Trip::to(goal, 4.0), Transform::at(Vec3::new(-5.0, 0.95, 0.0)));
let walker = app.world_mut().spawn(walker).id();
app.run_ticks(60 * 10).unwrap();
assert!(app.world().get::<Way>(walker).unwrap().has_arrived());
```

## In a script

```rust
use ae_gem_navigation::Travels;
use astra_engine::prelude::*;

script! {
    /// Hunts the player, round every corner.
    pub struct Hunter {
        /// How fast it runs.
        speed: f32 = 3.5,
    }
}

impl Script for Hunter {
    fn start(&mut self, me: &mut Me) {
        if let Some(player) = me.find("Player") {
            me.go_after(player, self.speed);
        }
    }
}
```

## How it works

There is nothing to prepare. Where somebody walks, the gem measures the ground: it looks down
on a grid of cells and tests whether that size of character has room there. When something
that others have to walk round comes, goes or has been moved, the tiles around it are measured
again.

Everybody who goes to the same place shares one search, which runs from there to them. So ten
thousand who hunt one player cost little more than one.

## Limits

Ladders, doors and lifts are not found by themselves: a [`Passage`](passage.md) tells where they are. Jumps
and drops are found for those whose [`Traveller`](traveller.md) says how far they go, but on ledges and gaps
narrower than 1 m some are missed. What moves all the time, like a lift, counts where it was when it last lay still. Land has
a floor only where physics has loaded it.

## Network

Nothing replicates or persists. The server finds the ways, and clients see characters move.

## Structs

| Name | What it is |
|---|---|
| [`Area`](area.md) | A box in which one goes less gladly, or not at all: mud, fire, a street, a camp of enemies. |
| [`Calls`](calls.md) | Which doors and lifts are [`Wanted`](wanted.md) in this tick, for systems. |
| [`Flyer`](flyer.md) | Flies where a [`Trip`](trip.md) leads, around whatever is in the way. |
| [`Navigate`](navigate.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which ways are found. |
| [`NavigationGem`](navigationgem.md) | Lets every [`Character`](../ae-gem-physics/character.md) with a [`Trip`](trip.md) find its way. |
| [`Nearby`](nearby.md) | A place that somebody can walk to. |
| [`Passage`](passage.md) | A way that is not simply walked. |
| [`Paths`](paths.md) | What is known about the ground and the ways on it. |
| [`Traveller`](traveller.md) | What somebody can do on the way. |
| [`Trip`](trip.md) | Sends a [`Character`](../ae-gem-physics/character.md) or a [`Flyer`](flyer.md) somewhere. |
| [`Wanted`](wanted.md) | Said to a door or a lift by somebody who comes, once in a second as long as it waits. |
| [`Way`](way.md) | Where somebody with a [`Trip`](trip.md) is on the way. |

## Enums

| Name | What it is |
|---|---|
| [`Destination`](destination.md) | Where a [`Trip`](trip.md) leads. |
| [`Going`](going.md) | How a [`Trip`](trip.md) goes on. |
| [`How`](how.md) | How one gets through a [`Passage`](passage.md). |

## Traits

| Name | What it is |
|---|---|
| [`Habits`](habits.md) | What characters do on and on, for [`Me`](../ae-script/me.md). |
| [`HabitsOne`](habitsone.md) | The same as [`Habits`](habits.md), for [`One`](../ae-script/one.md) of a crowd. |
| [`Travels`](travels.md) | Finding ways, for [`Me`](../ae-script/me.md). |
| [`TravelsOne`](travelsone.md) | What of [`Travels`](travels.md) there is for [`One`](../ae-script/one.md) of a crowd. |

## Constants

### AREA

```rust
const AREA: &str = "area";
```

The key of the part for a box in which one goes less gladly, or not at all.

### FLYER

```rust
const FLYER: &str = "flyer";
```

The key of the part for something that finds its way through the air.

### PASSAGE

```rust
const PASSAGE: &str = "passage";
```

The key of the part for a way that is not simply walked.

### TRAVELLER

```rust
const TRAVELLER: &str = "traveller";
```

The key of the part that tells what a character can do on its way.
