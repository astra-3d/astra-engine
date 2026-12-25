---
title: "One"
description: "One of many scripts that run at the same time, in Script::crowd_update."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/crowd.rs"
generated: true
---

# One

```rust
use astra_engine::prelude::*;
```

One of many scripts that run at the same time, in [`Script::crowd_update`](script.md#crowd_update).

It sees the world as it was before the first of them ran, so it does not matter who comes
first. It can change only itself. Everything else waits for [`later`](one.md#later).

## Functions

| Name | What it does |
|---|---|
| [`entity`](#entity) | The object. |
| [`delta`](#delta) | How long a tick takes, in seconds. |
| [`place`](#place) | Where it is, exact everywhere. |
| [`set_place`](#set_place) | Puts it somewhere. |
| [`position`](#position) | Where it is, in metres from the middle of the world. |
| [`set_position`](#set_position) | Puts it somewhere, in metres from the middle of the world. |
| [`walk`](#walk) | Moves it along the axes of the world. |
| [`walk_ahead`](#walk_ahead) | Moves it along its own axes: x is to its right, y is up, and -z is ahead. |
| [`rotation`](#rotation) | How it is turned. |
| [`set_rotation`](#set_rotation) | Turns it to a fixed direction. |
| [`forward`](#forward) | The direction in which it looks. |
| [`look_along`](#look_along) | Lets it look along a way, on level ground. |
| [`place_of`](#place_of) | Where another object was before this tick. |
| [`way_to`](#way_to) | The way to another object, in metres. |
| [`nearest`](#nearest) | The nearest object with another kind of script, up to a distance. |
| [`each_near`](#each_near) | Looks at each of the same crowd that is up to 20 m away, with the way to it. |
| [`random`](#random) | Any number from 0 up to, but not, 1. |
| [`dice`](#dice) | Chance with more functions, as [`Me::dice`](me.md#dice). |
| [`get`](#get) | A component as it was before this tick. |
| [`get_of`](#get_of) | A component of another object as it was before this tick. |
| [`resource`](#resource) | Something that there is only once in the world. |
| [`peek`](#peek) | The whole world as it was before this tick, for everything that is not here. |
| [`put`](#put) | Gives it a component, or another value of one that it has. |
| [`later`](#later) | Does something that reaches further, such as sending a message, after all of the crowd have run. |
| [`has_tag`](#has_tag) | Whether another object has a word in its part **Tags**. |
| [`nearest_tagged`](#nearest_tagged) | The nearest other object with a word, up to a distance. |
| [`note`](#note) | Says something about this object, as [`Me::note`](me.md#note) does. |
| [`draw_line`](#draw_line) | Draws a line that the editor shows, as [`Me::draw_line`](me.md#draw_line) does. |
| [`draw_ball`](#draw_ball) | Draws a ball of lines, as [`Me::draw_ball`](me.md#draw_ball) does. |
| [`draw_box`](#draw_box) | Draws the edges of a box with a middle, a turn and a size. |
| [`draw_arrow`](#draw_arrow) | Draws an arrow, such as for a speed. |
| [`draw_path`](#draw_path) | Draws lines from each place to the next, such as for a way. |

### entity

```rust
fn entity(&self) -> Entity
```

The object.

**Returns** `Entity`

### delta

```rust
fn delta(&self) -> f32
```

How long a tick takes, in seconds.

**Returns** `f32`

### place

```rust
fn place(&self) -> Position
```

Where it is, exact everywhere.

**Returns** [`Position`](../ae-world/position.md)

### set_place

```rust
fn set_place(&mut self, place: Position)
```

Puts it somewhere.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)

### position

```rust
fn position(&self) -> Vec3
```

Where it is, in metres from the middle of the world.

**Returns** `Vec3`

### set_position

```rust
fn set_position(&mut self, position: Vec3)
```

Puts it somewhere, in metres from the middle of the world.

**Parameters**

- `position`: `Vec3`

### walk

```rust
fn walk(&mut self, way: Vec3)
```

Moves it along the axes of the world.

**Parameters**

- `way`: `Vec3`

### walk_ahead

```rust
fn walk_ahead(&mut self, way: Vec3)
```

Moves it along its own axes: x is to its right, y is up, and -z is ahead.

**Parameters**

- `way`: `Vec3`

### rotation

```rust
fn rotation(&self) -> Quat
```

How it is turned.

**Returns** `Quat`

### set_rotation

```rust
fn set_rotation(&mut self, rotation: Quat)
```

Turns it to a fixed direction.

**Parameters**

- `rotation`: `Quat`

### forward

```rust
fn forward(&self) -> Vec3
```

The direction in which it looks.

**Returns** `Vec3`

### look_along

```rust
fn look_along(&mut self, way: Vec3)
```

Lets it look along a way, on level ground.

**Parameters**

- `way`: `Vec3`

### place_of

```rust
fn place_of(&self, other: Entity) -> Option<Position>
```

Where another object was before this tick.

**Parameters**

- `other`: `Entity`

**Returns** [`Option<Position>`](../ae-world/position.md)

### way_to

```rust
fn way_to(&self, other: Entity) -> Option<Vec3>
```

The way to another object, in metres.

**Parameters**

- `other`: `Entity`

**Returns** `Option<Vec3>`

### nearest

```rust
fn nearest<S: Script>(&mut self, reach: f32) -> Option<Entity>
```

The nearest object with another kind of script, up to a distance. Every one of the crowd
looks at all of them, so this is for few, such as players.

**Parameters**

- `reach`: `f32`

**Returns** `Option<Entity>`

### each_near

```rust
fn each_near(&self, reach: f32, each: impl FnMut(Entity, Vec3))
```

Looks at each of the same crowd that is up to 20 m away, with the way to it.

**Parameters**

- `reach`: `f32`
- `each`: `impl FnMut(Entity, Vec3)`

### random

```rust
fn random(&mut self) -> f32
```

Any number from 0 up to, but not, 1.

**Returns** `f32`

### dice

```rust
fn dice(&mut self) -> &mut Dice
```

Chance with more functions, as [`Me::dice`](me.md#dice).

**Returns** [`&mut Dice`](dice.md)

### get

```rust
fn get<C: Component>(&self) -> Option<&C>
```

A component as it was before this tick.

**Returns** `Option<&C>`

### get_of

```rust
fn get_of<C: Component>(&self, other: Entity) -> Option<&C>
```

A component of another object as it was before this tick.

**Parameters**

- `other`: `Entity`

**Returns** `Option<&C>`

### resource

```rust
fn resource<R: Resource>(&self) -> Option<&R>
```

Something that there is only once in the world.

**Returns** `Option<&R>`

### peek

```rust
fn peek(&self) -> &World
```

The whole world as it was before this tick, for everything that is not here.

**Returns** `&World`

### put

```rust
fn put<C: Component<Mutability = Mutable>>(&mut self, value: C)
```

Gives it a component, or another value of one that it has. It is there after all of the
crowd have run. For the place, use [`walk`](one.md#walk) and the like.

**Parameters**

- `value`: `C`

### later

```rust
fn later(&mut self, act: impl FnOnce(&mut Me<'_>) + Send + 'static)
```

Does something that reaches further, such as sending a message, after all of the crowd
have run. This happens one after the other, so it is for what is rare.

**Parameters**

- `act`: [`impl FnOnce(&mut Me<'_>) + Send + 'static`](me.md)

### has_tag

```rust
fn has_tag(&self, other: Entity, tag: &str) -> bool
```

Whether another object has a word in its part **Tags**.

**Parameters**

- `other`: `Entity`
- `tag`: `&str`

**Returns** `bool`

### nearest_tagged

```rust
fn nearest_tagged(&self, tag: &str, reach: f32) -> Option<Entity>
```

The nearest other object with a word, up to a distance.

**Parameters**

- `tag`: `&str`
- `reach`: `f32`

**Returns** `Option<Entity>`

### note

```rust
fn note(&self, name: &str, text: impl Display)
```

Says something about this object, as [`Me::note`](me.md#note) does.

**Parameters**

- `name`: `&str`
- `text`: `impl Display`

### draw_line

```rust
fn draw_line(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32)
```

Draws a line that the editor shows, as [`Me::draw_line`](me.md#draw_line) does.

**Parameters**

- `from`: `Vec3`
- `to`: `Vec3`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_ball

```rust
fn draw_ball(&self, middle: Vec3, radius: f32, color: Hue, seconds: f32)
```

Draws a ball of lines, as [`Me::draw_ball`](me.md#draw_ball) does.

**Parameters**

- `middle`: `Vec3`
- `radius`: `f32`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_box

```rust
fn draw_box(&self, middle: Vec3, turn: Quat, size: Vec3, color: Hue, seconds: f32)
```

Draws the edges of a box with a middle, a turn and a size.

**Parameters**

- `middle`: `Vec3`
- `turn`: `Quat`
- `size`: `Vec3`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_arrow

```rust
fn draw_arrow(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32)
```

Draws an arrow, such as for a speed.

**Parameters**

- `from`: `Vec3`
- `to`: `Vec3`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_path

```rust
fn draw_path(&self, places: &[Vec3], color: Hue, seconds: f32)
```

Draws lines from each place to the next, such as for a way.

**Parameters**

- `places`: `&[Vec3]`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`
