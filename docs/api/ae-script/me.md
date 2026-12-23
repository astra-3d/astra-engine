---
title: "Me"
description: "The object that a script is on, and through it the whole world."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/me.rs"
generated: true
---

# Me

```rust
use astra_engine_client::prelude::*;
```

The object that a script is on, and through it the whole world.

Places are in metres from the middle of the world. Very far away, use
[`place`](me.md#place), which stays exact.

## Functions

| Name | What it does |
|---|---|
| [`entity`](#entity) | The object. |
| [`other`](#other) | Another object, to do the same things with it. |
| [`is_there`](#is_there) | Whether the object is still there. |
| [`name`](#name) | Its name in the scene. |
| [`delta`](#delta) | Seconds since the last frame, or the length of a tick in [`fixed_update`](script.md#fixed_update). |
| [`time`](#time) | Seconds that the game has run. |
| [`place`](#place) | Where it is, exact at any distance. |
| [`set_place`](#set_place) | Puts it somewhere. |
| [`position`](#position) | Where it is, in metres from the middle of the world. |
| [`set_position`](#set_position) | Puts it somewhere, in metres from the middle of the world. |
| [`walk`](#walk) | Moves it along the axes of the world. |
| [`walk_ahead`](#walk_ahead) | Moves it along its own axes: x is to its right, y is up, and -z is ahead. |
| [`rotation`](#rotation) | How it is turned. |
| [`set_rotation`](#set_rotation) | Turns it to a direction of its own. |
| [`turn`](#turn) | Turns it further, by degrees around the x, y and z axes of the world. |
| [`turn_own`](#turn_own) | Turns it further, by degrees around its own x, y and z axes. |
| [`look_at`](#look_at) | Turns its front to a place, with its head up. |
| [`forward`](#forward) | The direction of its front. |
| [`right`](#right) | The direction to its right. |
| [`scale`](#scale) | How large it is along its own axes. |
| [`set_scale`](#set_scale) | Makes it larger or smaller. |
| [`input`](#input) | Keys, the mouse and gamepads. |
| [`key`](#key) | Whether a key is held. |
| [`key_pressed`](#key_pressed) | Whether a key was pressed in this frame. |
| [`button`](#button) | Whether a mouse button is held. |
| [`find`](#find) | The first object with a name. |
| [`target`](#target) | The object that was chosen in the editor for a field. |
| [`spawn`](#spawn) | Puts another one of an object of the scene into the world, with everything inside of it, at a place. |
| [`destroy`](#destroy) | Takes the object out of the world, with everything inside of it, once the script has done what it does now. |
| [`get`](#get) | A component of the object. |
| [`get_mut`](#get_mut) | A component of the object, to change it. |
| [`insert`](#insert) | Gives the object a component. |
| [`script`](#script) | Another script on the object. |
| [`resource`](#resource) | Something that there is only one of in the world, such as a list of scores. |
| [`world`](#world) | The whole world, for everything that is not here. |

### entity

```rust
fn entity(&self) -> Entity
```

The object.

**Returns** `Entity`

### other

```rust
fn other(&mut self, entity: Entity) -> Me<'_>
```

Another object, to do the same things with it.

**Parameters**

- `entity`: `Entity`

**Returns** [`Me<'_>`](me.md)

### is_there

```rust
fn is_there(&self) -> bool
```

Whether the object is still there.

**Returns** `bool`

### name

```rust
fn name(&self) -> &str
```

Its name in the scene.

**Returns** `&str`

### delta

```rust
fn delta(&self) -> f32
```

Seconds since the last frame, or the length of a tick in
[`fixed_update`](script.md#fixed_update). Multiply speeds with it.

**Returns** `f32`

### time

```rust
fn time(&self) -> f64
```

Seconds that the game has run.

**Returns** `f64`

### place

```rust
fn place(&self) -> Position
```

Where it is, exact at any distance.

**Returns** [`Position`](../ae-world/position.md)

### set_place

```rust
fn set_place(&mut self, place: Position)
```

Puts it somewhere. A place that is not finite is ignored.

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

Turns it to a direction of its own.

**Parameters**

- `rotation`: `Quat`

### turn

```rust
fn turn(&mut self, degrees: Vec3)
```

Turns it further, by degrees around the x, y and z axes of the world.

**Parameters**

- `degrees`: `Vec3`

### turn_own

```rust
fn turn_own(&mut self, degrees: Vec3)
```

Turns it further, by degrees around its own x, y and z axes.

**Parameters**

- `degrees`: `Vec3`

### look_at

```rust
fn look_at(&mut self, target: Vec3)
```

Turns its front to a place, with its head up.

**Parameters**

- `target`: `Vec3`

### forward

```rust
fn forward(&self) -> Vec3
```

The direction of its front.

**Returns** `Vec3`

### right

```rust
fn right(&self) -> Vec3
```

The direction to its right.

**Returns** `Vec3`

### scale

```rust
fn scale(&self) -> Vec3
```

How large it is along its own axes.

**Returns** `Vec3`

### set_scale

```rust
fn set_scale(&mut self, scale: Vec3)
```

Makes it larger or smaller.

**Parameters**

- `scale`: `Vec3`

### input

```rust
fn input(&self) -> &Input
```

Keys, the mouse and gamepads. Keys that were just pressed belong into
[`update`](script.md#update), as there can be frames without a tick.

**Returns** [`&Input`](../ae-platform/input.md)

### key

```rust
fn key(&self, key: KeyCode) -> bool
```

Whether a key is held.

**Parameters**

- `key`: `KeyCode`

**Returns** `bool`

### key_pressed

```rust
fn key_pressed(&self, key: KeyCode) -> bool
```

Whether a key was pressed in this frame.

**Parameters**

- `key`: `KeyCode`

**Returns** `bool`

### button

```rust
fn button(&self, button: MouseButton) -> bool
```

Whether a mouse button is held.

**Parameters**

- `button`: `MouseButton`

**Returns** `bool`

### find

```rust
fn find(&mut self, name: &str) -> Option<Entity>
```

The first object with a name. It looks at all of them, so do it in
[`start`](script.md#start) and keep what it finds.

**Parameters**

- `name`: `&str`

**Returns** `Option<Entity>`

### target

```rust
fn target(&self, target: Target) -> Option<Entity>
```

The object that was chosen in the editor for a field. Nothing if there is none or it is
gone.

**Parameters**

- `target`: [`Target`](target.md)

**Returns** `Option<Entity>`

### spawn

```rust
fn spawn(&mut self, name: &str, position: Vec3) -> Option<Entity>
```

Puts another one of an object of the scene into the world, with everything inside of
it, at a place. The object can be turned off in the scene, so that it is only a pattern.

**Parameters**

- `name`: `&str`
- `position`: `Vec3`

**Returns** `Option<Entity>`

### destroy

```rust
fn destroy(&mut self)
```

Takes the object out of the world, with everything inside of it, once the script has
done what it does now.

### get

```rust
fn get<C: Component>(&self) -> Option<&C>
```

A component of the object.

**Returns** `Option<&C>`

### get_mut

```rust
fn get_mut<C: Component<Mutability = Mutable>>(&mut self) -> Option<Mut<'_, C>>
```

A component of the object, to change it.

**Returns** `Option<Mut<'_, C>>`

### insert

```rust
fn insert(&mut self, bundle: impl Bundle)
```

Gives the object a component.

**Parameters**

- `bundle`: `impl Bundle`

### script

```rust
fn script<S: Script>(&mut self) -> Option<&mut S>
```

Another script on the object. A script cannot reach itself in this way while it runs.

**Returns** `Option<&mut S>`

### resource

```rust
fn resource<R: Resource>(&self) -> Option<&R>
```

Something that there is only one of in the world, such as a list of scores.

**Returns** `Option<&R>`

### world

```rust
fn world(&mut self) -> &mut World
```

The whole world, for everything that is not here.

**Returns** `&mut World`
