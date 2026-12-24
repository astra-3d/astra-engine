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

Nobody jumps or lets themselves fall on the way. What moves all the time, like a lift, counts
where it was when it last lay still. Land has a floor only where physics has loaded it.

## Network

Nothing replicates or persists. The server finds the ways, and clients see characters move.

## Structs

| Name | What it is |
|---|---|
| [`Navigate`](navigate.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which ways are found. |
| [`NavigationGem`](navigationgem.md) | Lets every [`Character`](../ae-gem-physics/character.md) with a [`Trip`](trip.md) find its way. |
| [`Paths`](paths.md) | What is known about the ground and the ways on it. |
| [`Trip`](trip.md) | Sends a [`Character`](../ae-gem-physics/character.md) somewhere. |
| [`Way`](way.md) | Where somebody with a [`Trip`](trip.md) is on the way. |

## Enums

| Name | What it is |
|---|---|
| [`Destination`](destination.md) | Where a [`Trip`](trip.md) leads. |
| [`Going`](going.md) | How a [`Trip`](trip.md) goes on. |

## Traits

| Name | What it is |
|---|---|
| [`Travels`](travels.md) | Finding ways, for [`Me`](../ae-script/me.md). |
| [`TravelsOne`](travelsone.md) | What of [`Travels`](travels.md) there is for [`One`](../ae-script/one.md) of a crowd. |
