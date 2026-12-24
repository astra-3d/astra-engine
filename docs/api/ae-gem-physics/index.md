---
title: "ae-gem-physics"
description: "A gem with rigid bodies: things that fall, roll, collide and push each other, on servers too."
source: "gems/physics/shared"
generated: true
---

# ae-gem-physics

Rigid bodies: things that fall, roll, collide and push each other.

[Rapier](https://rapier.rs) solves the contacts. Everything around it is the engine's own:
components, places in a world without an edge, and what games ask. No type of Rapier is
public, so it can be changed for something else.

## Owns

| | |
|---|---|
| [`Collider`](collider.md) | A form that others cannot pass. Alone it never moves, like a floor |
| [`Body`](body.md) | Makes it move: [freely](moves.md#freely), or [by rules](moves.md#byrules) like a lift |
| [`Velocity`](velocity.md), [`Pushes`](pushes.md) | How a body moves now, and what acts on it |
| [`Character`](character.md) | Walks like a person, over steps and slopes |
| [`Joint`](joint.md) | Holds a body to another one: hinges, sliders, ropes, springs |
| [`PartOf`](partof.md) | A collider that belongs to the body of another entity |
| [`Physics`](physics.md) | Gravity, rays, and who touches whom |

```rust
use ae_gem_physics::{Body, Collider, PhysicsGem, Shape};
use astra_engine::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsGem);
let floor = Shape::Box(Vec3::new(20.0, 1.0, 20.0));
app.world_mut().spawn((Collider::new(floor), Transform::at(Vec3::Y * -0.5)));
let ball = (Body::default(), Collider::new(Shape::Ball(0.5)));
let ball = app.world_mut().spawn((ball, Transform::at(Vec3::Y * 5.0))).id();
app.run_ticks(60).unwrap();
let place = app.world().get::<Transform>(ball).unwrap().translation;
assert!((place.y - 0.5).abs() < 0.02);
```

## In a scene

The gem adds the parts `Body`, `Collider`, `Character` and `Joint`, and new shapes get a collider
by themselves. A collider or a joint belongs to the body of the nearest object above it that has
one. Scripts are told when their object touches another one, and [`Physical`](physical.md) gives them speed,
pushes and rays. All of this is the same on a server.

```rust
use ae_gem_physics::{Physical, PhysicsGem};
use astra_engine::prelude::*;

script! {
    /// Jumps, and dies in lava.
    pub struct Hero {
        #[unit("m")]
        jump: f32 = 1.2,
    }
}

impl Script for Hero {
    fn update(&mut self, me: &mut Me) {
        let ahead = f32::from(u8::from(me.key(KeyCode::KeyW)));
        me.go(Vec3::NEG_Z * ahead * 4.0);
        if me.key_pressed(KeyCode::Space) {
            me.jump(self.jump);
        }
    }

    fn on_trigger_enter(&mut self, me: &mut Me, other: Entity) {
        if me.other(other).name() == "Lava" {
            me.destroy();
        }
    }
}

let mut app = App::new();
app.add_gem(PhysicsGem).add_script::<Hero>();
```

A game for one player is best with 60 ticks in a second
(`App::set_tick_rate`), because keys then reach bodies sooner.

## Time

Everything happens in [`FixedUpdate`](../ae-app/fixedupdate.md), in the set [`Simulate`](simulate.md). A tick is divided into steps
of at most 1/60 s, so a game with 20 ticks in a second is as stable as one with 60.

## Moving things by hand

Changing the [`Transform`](../ae-world/transform.md) of a free body puts it there at once. One that moves by rules
goes there within the tick, and takes along what stands on it. A collider without a body can
be moved too, but pushes nothing on its way.

## Far away

Rapier has numbers that are exact to a millimetre within 8 km. The origin follows the
bodies that move, in whole sectors, so it does not matter where in the world they are. It
does matter how far they are from each other: one [`App`](../ae-app/app.md) should not simulate things that
are more than some 10 km apart.

## Network

Nothing replicates or persists by itself. The server decides, and a game replicates
[`Transform`](../ae-world/transform.md) and, if clients need it, [`Velocity`](velocity.md). Two machines do not promise the same
result to the last digit.

## Structs

| Name | What it is |
|---|---|
| [`Body`](body.md) | Lets an entity move with everything that is a part of it. |
| [`Cast`](cast.md) | A ray that is about to be sent, from [`Casts::cast`](casts.md#cast) or [`Casts::cast_to`](casts.md#cast_to). |
| [`Character`](character.md) | Lets an entity walk like a person. |
| [`Collider`](collider.md) | A form that others cannot pass. |
| [`Footing`](footing.md) | How a [`Character`](character.md) stands. |
| [`Heights`](heights.md) | The heights of a [`Shape::Ground`](shape.md#ground), at the corners of squares. |
| [`Hit`](hit.md) | What a ray has met. |
| [`Joint`](joint.md) | Holds the [`Body`](body.md) of an entity to another one, or to the world. |
| [`Layers`](layers.md) | Which colliders meet: both have to be in a layer that the other one looks at. |
| [`Locks`](locks.md) | Axes of the world along and around which a free body does not move. |
| [`Look`](look.md) | What a question looks at. |
| [`ModelError`](modelerror.md) | Why the triangles of a model could not be read. |
| [`Motor`](motor.md) | Turns or moves a [`Joint`](joint.md) by itself. |
| [`PartOf`](partof.md) | Makes the [`Collider`](collider.md) of this entity belong to the [`Body`](body.md) of another one. |
| [`Physics`](physics.md) | Everything that is simulated in this application. |
| [`PhysicsGem`](physicsgem.md) | Lets everything with a [`Body`](body.md) or a [`Collider`](collider.md) move and collide, in scenes and for scripts too. |
| [`Pushes`](pushes.md) | What acts on a free body in the next tick. |
| [`Simulate`](simulate.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which bodies move. |
| [`Touch`](touch.md) | Two colliders that began or stopped to touch in the last tick. |
| [`Triangles`](triangles.md) | The triangles of a [`Shape::Mesh`](shape.md#mesh). |
| [`Velocity`](velocity.md) | How a body moves. |
| [`Walk`](walk.md) | Where a [`Character`](character.md) wants to go. |

## Enums

| Name | What it is |
|---|---|
| [`Link`](link.md) | The way in which a [`Joint`](joint.md) holds a body. |
| [`Moves`](moves.md) | What moves a body. |
| [`Shape`](shape.md) | The form of a [`Collider`](collider.md), around the place of its entity. |

## Traits

| Name | What it is |
|---|---|
| [`Casts`](casts.md) | Rays of all kinds, for [`Me`](../ae-script/me.md) and for [`One`](../ae-script/one.md) of a crowd. |
| [`Physical`](physical.md) | Physics for [`Me`](../ae-script/me.md). |
| [`PhysicalOne`](physicalone.md) | What of [`Physical`](physical.md) there is for [`One`](../ae-script/one.md) of a crowd. |

## Constants

### BODY

```rust
const BODY: &str = "body";
```

The key of the part that lets an object move.

### CHARACTER

```rust
const CHARACTER: &str = "character";
```

The key of the part that lets an object walk.

### COLLIDER

```rust
const COLLIDER: &str = "collider";
```

The key of the part that others cannot pass.

### JOINT

```rust
const JOINT: &str = "joint";
```

The key of the part that holds a body to another one.
