---
title: "Animated"
description: "Movements for Me, for objects with the part Animation."
kind: "trait"
package: "ae-gem-animation"
source: "gems/animation/shared/src/part.rs"
generated: true
---

# Animated

```rust
use ae_gem_animation::Animated;
```

Movements for [`Me`](../ae-script/me.md), for objects with the part `Animation`. Names are those in the file of
the model, and large and small letters do not matter.

## What it needs

| Name | What it does |
|---|---|
| [`animate`](#animate) | Begins a movement. |
| [`walk_again`](#walk_again) | Ends what was begun with [`animate`](animated.md#animate): it stands, walks and runs by itself again, or does what its graph says. |
| [`next_animation`](#next_animation) | Goes on to what comes [after](act.md#then) the movement that was begun last, or ends it. |
| [`flinch`](#flinch) | Gives way to a blow with a part of the body and comes back by itself, while everything else goes on: `me.flinch("head", Vec3::X * 6.0)`. |
| [`flinch_at`](#flinch_at) | Like [`flinch`](animated.md#flinch), at a place in the world, such as where a bullet has hit. |
| [`animation`](#animation) | The name of the movement that it does. |
| [`is_animating`](#is_animating) | Whether it does this movement. |
| [`animation_part`](#animation_part) | How much of the movement is done, from 0 to 1, such as to know when a sword is in front. |
| [`set_animation_speed`](#set_animation_speed) | How fast the movement is. |
| [`set_animation_value`](#set_animation_value) | Sets a value of its graph: `me.set_animation_value("fear", 0.5)`. |
| [`switch_animation`](#switch_animation) | Turns a value of its graph on or off, which is 1 or 0: `me.switch_animation("armed", true)`. |
| [`animation_value`](#animation_value) | A value of its graph, also one that nobody sets, such as `speed`. |
| [`fire_animation`](#fire_animation) | Tells its graph that something happens now: `me.fire_animation("jump")`. |
| [`animation_state`](#animation_state) | The state in which a layer of its graph is. |
| [`animation_travel`](#animation_travel) | How far a movement that [travels](act.md#travels) has gone in the last tick, in metres in the world. |
| [`animation_turn`](#animation_turn) | How far a movement that [travels](act.md#travels) has turned in the last tick, in radians to the left: `me.turn(Quat::from_rotation_y(me.animation_turn()))`. |
| [`is_in_state`](#is_in_state) | Whether the graph is in a state of its first layer, or in one inside of it: `Air` is also so in `Air/Land`. |
| [`is_during`](#is_during) | Whether a [moment](moment.md) that has an end goes on, such as the time in which a sword can hurt. |
| [`set_feet_on_ground`](#set_feet_on_ground) | Puts the feet on steps and slopes, or no longer. |
| [`look_with_head`](#look_with_head) | Turns its head to a place or an object, as long as that is not behind it: `me.look_with_head(enemy)`. |
| [`look_ahead`](#look_ahead) | Looks ahead again. |
| [`reach`](#reach) | Reaches for a place or an object with a hand: `me.reach("right hand", door_handle)`. |
| [`reach_turned`](#reach_turned) | Like [`reach`](animated.md#reach), and the hand is turned with the thing, such as the left hand on a rifle. |
| [`take_back`](#take_back) | Takes a hand back that reached for something. |
| [`hold`](#hold) | Takes an object into a hand, or onto another joint: `me.hold(sword, "right hand")`. |
| [`put_down`](#put_down) | Lets an object go that it holds. |
| [`want_to_go`](#want_to_go) | Says how fast and where it wants to go, in m/s, for a state of its graph that chooses its movements by itself: `me.want_to_go(wish)`. |
| [`fall`](#fall) | Falls to the ground like a real body: `me.fall(blow * 3.0)`, where the blow is a speed in m/s that it gets in addition. |
| [`get_up`](#get_up) | Gets up from the ground, in some seconds. |
| [`is_down`](#is_down) | Whether it falls, lies on the ground or gets up. |
| [`lies_still`](#lies_still) | Whether it has fallen and does not move any more. |
| [`set_shape`](#set_shape) | Shows so much of a shape that blends, from 0 to 1, whatever its movements say: `me.set_shape("jawOpen", 0.4, 0.1)` opens the mouth in a tenth of a second. |
| [`free_shape`](#free_shape) | Gives a shape back to its movements, in some seconds. |
| [`shape`](#shape) | How much of a shape is seen. |
| [`set_blinking`](#set_blinking) | Lets the eyes blink by themselves, or no longer, such as for somebody who sleeps. |
| [`joint_position`](#joint_position) | Where a joint is, such as `right hand` or a name in the file. |

### animate

```rust
fn animate(&mut self, act: impl Into<Act>) -> bool
```

Begins a movement. `me.animate("Wave")` does it again and again, and
`me.animate(Act::once("Attack"))` once. False if the model has none with this name.

One that stands and walks by itself, or has a graph, goes back to that after a movement
that is done once. One that is done again and again goes on until
[`walk_again`](animated.md#walk_again).

**Parameters**

- `act`: [`impl Into<Act>`](act.md)

**Returns** `bool`

### walk_again

```rust
fn walk_again(&mut self)
```

Ends what was begun with [`animate`](animated.md#animate): it stands, walks and runs by itself
again, or does what its graph says.

### next_animation

```rust
fn next_animation(&mut self)
```

Goes on to what comes [after](act.md#then) the movement that was begun last, or ends it.

### flinch

```rust
fn flinch(&mut self, joint: &str, kick: Vec3) -> bool
```

Gives way to a blow with a part of the body and comes back by itself, while everything
else goes on: `me.flinch("head", Vec3::X * 6.0)`. The kick is a speed in the world in m/s:
3 is a push, and 10 is a hard blow. It needs no movement in the file, and works for
animals too. False if there is no such joint.

**Parameters**

- `joint`: `&str`
- `kick`: `Vec3`

**Returns** `bool`

### flinch_at

```rust
fn flinch_at(&mut self, place: Position, kick: Vec3) -> bool
```

Like [`flinch`](animated.md#flinch), at a place in the world, such as where a bullet has hit. The
nearest part of the body gives way.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `kick`: `Vec3`

**Returns** `bool`

### animation

```rust
fn animation(&self) -> Option<&str>
```

The name of the movement that it does.

**Returns** `Option<&str>`

### is_animating

```rust
fn is_animating(&self, motion: &str) -> bool
```

Whether it does this movement.

**Parameters**

- `motion`: `&str`

**Returns** `bool`

### animation_part

```rust
fn animation_part(&self) -> f32
```

How much of the movement is done, from 0 to 1, such as to know when a sword is in front.

**Returns** `f32`

### set_animation_speed

```rust
fn set_animation_speed(&mut self, speed: f32)
```

How fast the movement is. 1 is as in the file, and at 0 it freezes.

**Parameters**

- `speed`: `f32`

### set_animation_value

```rust
fn set_animation_value(&mut self, name: &str, value: f32) -> bool
```

Sets a value of its graph: `me.set_animation_value("fear", 0.5)`. False if it has no
graph, or none with this value.

**Parameters**

- `name`: `&str`
- `value`: `f32`

**Returns** `bool`

### switch_animation

```rust
fn switch_animation(&mut self, name: &str, is_on: bool) -> bool
```

Turns a value of its graph on or off, which is 1 or 0:
`me.switch_animation("armed", true)`. False if it has no graph, or none with this value.

**Parameters**

- `name`: `&str`
- `is_on`: `bool`

**Returns** `bool`

### animation_value

```rust
fn animation_value(&self, name: &str) -> Option<f32>
```

A value of its graph, also one that nobody sets, such as `speed`.

**Parameters**

- `name`: `&str`

**Returns** `Option<f32>`

### fire_animation

```rust
fn fire_animation(&mut self, name: &str) -> bool
```

Tells its graph that something happens now: `me.fire_animation("jump")`. False if it has
no graph, or none with this value.

**Parameters**

- `name`: `&str`

**Returns** `bool`

### animation_state

```rust
fn animation_state(&self, layer: usize) -> Option<&str>
```

The state in which a layer of its graph is. The first layer is 0.

**Parameters**

- `layer`: `usize`

**Returns** `Option<&str>`

### animation_travel

```rust
fn animation_travel(&self) -> Vec3
```

How far a movement that [travels](act.md#travels) has gone in the last tick, in metres in
the world. Ask for it once in each `fixed_update`, and go so far:
`me.walk(me.animation_travel())`.

**Returns** `Vec3`

### animation_turn

```rust
fn animation_turn(&self) -> f32
```

How far a movement that [travels](act.md#travels) has turned in the last tick, in radians to
the left: `me.turn(Quat::from_rotation_y(me.animation_turn()))`.

**Returns** `f32`

### is_in_state

```rust
fn is_in_state(&self, state: &str) -> bool
```

Whether the graph is in a state of its first layer, or in one inside of it: `Air` is also
so in `Air/Land`.

**Parameters**

- `state`: `&str`

**Returns** `bool`

### is_during

```rust
fn is_during(&self, moment: &str) -> bool
```

Whether a [moment](moment.md) that has an end goes on, such as the time in which a
sword can hurt.

**Parameters**

- `moment`: `&str`

**Returns** `bool`

### set_feet_on_ground

```rust
fn set_feet_on_ground(&mut self, is_on: bool) -> bool
```

Puts the feet on steps and slopes, or no longer. An object with a graph does this by
itself. False if the model has no two legs.

**Parameters**

- `is_on`: `bool`

**Returns** `bool`

### look_with_head

```rust
fn look_with_head(&mut self, goal: impl Into<Goal>) -> bool
```

Turns its head to a place or an object, as long as that is not behind it:
`me.look_with_head(enemy)`. False if the model has no head.

**Parameters**

- `goal`: [`impl Into<Goal>`](goal.md)

**Returns** `bool`

### look_ahead

```rust
fn look_ahead(&mut self)
```

Looks ahead again.

### reach

```rust
fn reach(&mut self, hand: &str, goal: impl Into<Goal>) -> bool
```

Reaches for a place or an object with a hand: `me.reach("right hand", door_handle)`. A foot
can do it too, such as on a pedal: `left foot`. It goes on until [`take_back`](animated.md#take_back), and follows what moves. False if the model has no
such hand.

**Parameters**

- `hand`: `&str`
- `goal`: [`impl Into<Goal>`](goal.md)

**Returns** `bool`

### reach_turned

```rust
fn reach_turned(&mut self, hand: &str, goal: impl Into<Goal>, turn: Quat) -> bool
```

Like [`reach`](animated.md#reach), and the hand is turned with the thing, such as the left hand
on a rifle. `turn` is how the hand is turned as seen from the thing.

**Parameters**

- `hand`: `&str`
- `goal`: [`impl Into<Goal>`](goal.md)
- `turn`: `Quat`

**Returns** `bool`

### take_back

```rust
fn take_back(&mut self, hand: &str)
```

Takes a hand back that reached for something.

**Parameters**

- `hand`: `&str`

### hold

```rust
fn hold(&mut self, thing: Entity, joint: &str) -> bool
```

Takes an object into a hand, or onto another joint: `me.hold(sword, "right hand")`. Its
middle comes to the joint, and it is turned as the model is in its file. One that falls
or collides should be told not to first. False if there is no such joint.

**Parameters**

- `thing`: `Entity`
- `joint`: `&str`

**Returns** `bool`

### put_down

```rust
fn put_down(&mut self, thing: Entity)
```

Lets an object go that it holds. It stays where it is.

**Parameters**

- `thing`: `Entity`

### want_to_go

```rust
fn want_to_go(&mut self, velocity: Vec3)
```

Says how fast and where it wants to go, in m/s, for a state of its graph that chooses its
movements by itself: `me.want_to_go(wish)`. Tell it what the player asks for, before that
is evened out, and it starts, stops and turns in time. Without it, it goes by how it
walks.

**Parameters**

- `velocity`: `Vec3`

### fall

```rust
fn fall(&mut self, kick: Vec3) -> bool
```

Falls to the ground like a real body: `me.fall(blow * 3.0)`, where the blow is a speed in
m/s that it gets in addition. It cannot walk until [`get_up`](animated.md#get_up). The object
comes along, also a character that the model is inside of. False if the model is not
built like a person.

**Parameters**

- `kick`: `Vec3`

**Returns** `bool`

### get_up

```rust
fn get_up(&mut self, seconds: f32)
```

Gets up from the ground, in some seconds. A movement that is begun at the same time, such
as one of the file that gets up, is seen more and more.

**Parameters**

- `seconds`: `f32`

### is_down

```rust
fn is_down(&self) -> bool
```

Whether it falls, lies on the ground or gets up.

**Returns** `bool`

### lies_still

```rust
fn lies_still(&self) -> bool
```

Whether it has fallen and does not move any more.

**Returns** `bool`

### set_shape

```rust
fn set_shape(&mut self, name: &str, value: f32, seconds: f32) -> bool
```

Shows so much of a shape that blends, from 0 to 1, whatever its movements say:
`me.set_shape("jawOpen", 0.4, 0.1)` opens the mouth in a tenth of a second. A name without
a side means both: `mouthSmile` is `mouthSmile_L` and `mouthSmile_R`. False if the model
has no such shape.

**Parameters**

- `name`: `&str`
- `value`: `f32`
- `seconds`: `f32`

**Returns** `bool`

### free_shape

```rust
fn free_shape(&mut self, name: &str, seconds: f32)
```

Gives a shape back to its movements, in some seconds. With an empty name all of them.

**Parameters**

- `name`: `&str`
- `seconds`: `f32`

### shape

```rust
fn shape(&self, name: &str) -> f32
```

How much of a shape is seen. 0 if the model does not have it.

**Parameters**

- `name`: `&str`

**Returns** `f32`

### set_blinking

```rust
fn set_blinking(&mut self, is_on: bool)
```

Lets the eyes blink by themselves, or no longer, such as for somebody who sleeps.

**Parameters**

- `is_on`: `bool`

### joint_position

```rust
fn joint_position(&self, joint: &str) -> Option<Position>
```

Where a joint is, such as `right hand` or a name in the file.

**Parameters**

- `joint`: `&str`

**Returns** [`Option<Position>`](../ae-world/position.md)
