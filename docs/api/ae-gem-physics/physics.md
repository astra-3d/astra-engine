---
title: "Physics"
description: "Everything that is simulated in this application."
kind: "resource"
package: "ae-gem-physics"
source: "gems/physics/shared/src/physics.rs"
generated: true
---

# Physics

```rust
use ae_gem_physics::Physics;
```

Everything that is simulated in this application.

## Fields

### gravity

`Vec3`

What pulls on free bodies, in m/s². The default is that of the earth, downwards.

## Functions

| Name | What it does |
|---|---|
| [`broken`](#broken) | The joints that broke in the last tick, by their entity. |
| [`touches`](#touches) | Who began and who stopped to touch in the last tick, in this order. |
| [`touching`](#touching) | Everything solid that touches an entity or a part of its body now, with the way out of it towards the entity. |
| [`awake`](#awake) | How many free bodies move at the moment. |
| [`ray`](#ray) | The first collider on the way from a place, up to a distance. |
| [`ball_ray`](#ball_ray) | The same for a ball that flies along the way. |
| [`has_room`](#has_room) | Whether an upright capsule has room at a place, which is its lowest point. |
| [`bounds`](#bounds) | The lowest and the highest corner of the box around the collider of an entity, as it was after the last tick. |
| [`around`](#around) | Everything that a ball around a place touches. |

### broken

```rust
fn broken(&self) -> &[Entity]
```

The joints that broke in the last tick, by their entity. They have lost their [`Joint`](joint.md).

**Returns** `&[Entity]`

### touches

```rust
fn touches(&self) -> &[Touch]
```

Who began and who stopped to touch in the last tick, in this order. Of the entities that
are gone by now it still tells.

**Returns** [`&[Touch]`](touch.md)

### touching

```rust
fn touching(&self, entity: Entity) -> impl Iterator<Item = (Entity, Vec3)>
```

Everything solid that touches an entity or a part of its body now, with the way out of it
towards the entity.

**Parameters**

- `entity`: `Entity`

**Returns** `impl Iterator<Item = (Entity, Vec3)>`

### awake

```rust
fn awake(&self) -> usize
```

How many free bodies move at the moment. Those that lie still sleep and cost nothing.

**Returns** `usize`

### ray

```rust
fn ray(&self, from: Position, way: Vec3, reach: f32, look: &Look) -> Option<Hit>
```

The first collider on the way from a place, up to a distance. The length of `way` does
not matter. It sees everything as it was after the last tick.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `way`: `Vec3`
- `reach`: `f32`
- `look`: [`&Look`](look.md)

**Returns** [`Option<Hit>`](hit.md)

### ball_ray

```rust
fn ball_ray(
    &self,
    from: Position,
    radius: f32,
    way: Vec3,
    reach: f32,
    look: &Look,
) -> Option<Hit>
```

The same for a ball that flies along the way. It finds what a thin ray would miss.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `way`: `Vec3`
- `reach`: `f32`
- `look`: [`&Look`](look.md)

**Returns** [`Option<Hit>`](hit.md)

### has_room

```rust
fn has_room(&self, place: Position, radius: f32, height: f32, look: &Look) -> bool
```

Whether an upright capsule has room at a place, which is its lowest point.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `height`: `f32`
- `look`: [`&Look`](look.md)

**Returns** `bool`

### bounds

```rust
fn bounds(&self, entity: Entity) -> Option<[Position; 2]>
```

The lowest and the highest corner of the box around the collider of an entity, as it was
after the last tick.

**Parameters**

- `entity`: `Entity`

**Returns** [`Option<[Position; 2]>`](../ae-world/position.md)

### around

```rust
fn around(&self, place: Position, radius: f32, look: &Look) -> Vec<Entity>
```

Everything that a ball around a place touches.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `look`: [`&Look`](look.md)

**Returns** `Vec<Entity>`

## Traits

`Component`, `Default`, `Resource`
