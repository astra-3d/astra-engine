---
title: "Figure"
description: "A character with a Graph, or one that does several things at the same time."
kind: "component"
package: "ae-gem-animation"
source: "gems/animation/shared/src/figure.rs"
generated: true
---

# Figure

```rust
use ae_gem_animation::Figure;
```

A character with a [`Graph`](graph.md), or one that does several things at the same time.

It needs an [`Animator`](animator.md). If the graph has no layers, as with [`over`](figure.md#over), the
movement of the `Animator` is what everything else goes over.

An entity that gets it also gets `Transform`.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | One that does what a graph says. |
| [`over`](#over) | One that does what its [`Animator`](animator.md) says, and has only come to do something else at the same time. |
| [`plan`](#plan) | The graph, ready for its model. |
| [`is_done`](#is_done) | Whether it goes over an [`Animator`](animator.md) and has nothing left to do, so that it can be taken away. |
| [`set`](#set) | Sets a value of the graph. |
| [`get`](#get) | A value of the graph, also one of [`Auto`](auto.md). |
| [`fire`](#fire) | Says that something happens now, such as a jump. |
| [`state`](#state) | The name of the state of a layer. |
| [`is_in`](#is_in) | Whether a layer is in a state or in one inside of it: `Air` is also so in `Air/Land`. |
| [`mixes`](#mixes) | The movements that a layer mixes, how much of each is done, and how much it counts. |
| [`stays`](#stays) | How many seconds a layer has been in its state. |
| [`fades`](#fades) | How much of the way from what it did before to what it does now is gone, from 0 to 1. |
| [`is_during`](#is_during) | Whether a [moment](moment.md) with an end goes on. |
| [`part`](#part) | How much of the movement of a layer is done, from 0 to 1. |
| [`seek`](#seek) | Goes to a place in the movement of a layer, from 0 to 1. |
| [`change`](#change) | Goes on with another graph, such as the same one after somebody has changed it. |
| [`motion`](#motion) | The movement that is seen most, and how much of it is done, from 0 to 1. |
| [`does`](#does) | Whether it does a movement, in any layer or over them. |
| [`play`](#play) | Does a movement over everything else, or over a part of the body. |
| [`play_then`](#play_then) | Does a movement after the one that was [played](figure.md#play) last, on the same part of the body: when that ends, or with [`go_on`](figure.md#go_on) if it is one that repeats. |
| [`go_on`](#go_on) | Goes on to what comes [after](figure.md#play_then) the movement that was played last. |
| [`stop`](#stop) | Ends everything that was [played](figure.md#play), softly. |
| [`set_speed`](#set_speed) | Changes how fast the last movement that was [played](figure.md#play) is. |
| [`set_feet`](#set_feet) | Puts the feet on uneven ground, or no longer. |
| [`has_feet`](#has_feet) | Whether its feet look for the ground. |
| [`look_at`](#look_at) | Turns the head to something, with some help of neck and chest, or ahead again with None. |
| [`reach`](#reach) | Reaches for something with a hand, or lets go with None. |
| [`reach_turned`](#reach_turned) | Like [`reach`](figure.md#reach). |
| [`hit`](#hit) | Gives way to a blow and comes back by itself, over whatever it does. |
| [`hit_at`](#hit_at) | Like [`hit`](figure.md#hit), at a place in the world, such as where a bullet comes in. |
| [`swings`](#swings) | How many joints [swing](sway.md) by themselves. |
| [`sway`](#sway) | Lets joints swing by themselves, such as hair, tails and capes: all that the settings name, and nothing any more without settings. |
| [`velocity`](#velocity) | How fast it goes, in metres per second in the world. |
| [`want`](#want) | Says how fast and where it wants to go, in metres per second in the world, for states that [choose](does.md#choose) by themselves. |
| [`is_down`](#is_down) | Whether it falls, lies on the ground or gets up. |
| [`hold`](#hold) | Shows a pose and nothing else, each spot seen from the joint above, until [`let_go`](figure.md#let_go). |
| [`let_go`](#let_go) | Does again what it did before [`hold`](figure.md#hold). |
| [`travel`](#travel) | How far the root has gone in the last tick, in metres, seen from the entity, without its scale. |
| [`turned`](#turned) | How far the root has turned to its left in the last tick, in radians. |
| [`heard`](#heard) | The names of the [moments](moment.md) that came in the last tick. |
| [`ended`](#ended) | The names of the [moments](moment.md) with an end that ended in the last tick, also because something else began. |
| [`is_watched`](#is_watched) | Whether poses are worked out. |
| [`set_watched`](#set_watched) | Says whether anybody needs the pose. |
| [`pace`](#pace) | Every how many ticks there is a new pose. |
| [`set_pace`](#set_pace) | Works out poses less often, for somebody who is far away. |
| [`between`](#between) | How many ticks have gone by since the last pose, and how many are between it and the one before. |
| [`poses`](#poses) | The last two poses, which are those of the last two ticks unless the [pace](figure.md#pace) is slower. |
| [`pose`](#pose) | The places of all joints after the last tick, seen from the model. |

### new

```rust
fn new(plan: Arc<Plan>) -> Self
```

One that does what a graph says.

**Parameters**

- `plan`: [`Arc<Plan>`](plan.md)

**Returns** `Self`

### over

```rust
fn over(motions: Arc<Motions>) -> Self
```

One that does what its [`Animator`](animator.md) says, and has only come to do something else at the
same time.

**Parameters**

- `motions`: [`Arc<Motions>`](motions.md)

**Returns** `Self`

### plan

```rust
fn plan(&self) -> &Arc<Plan>
```

The graph, ready for its model.

**Returns** [`&Arc<Plan>`](plan.md)

### is_done

```rust
fn is_done(&self) -> bool
```

Whether it goes over an [`Animator`](animator.md) and has nothing left to do, so that it can be taken
away.

**Returns** `bool`

### set

```rust
fn set(&mut self, name: &str, value: f32) -> bool
```

Sets a value of the graph. False if there is none with this name.

**Parameters**

- `name`: `&str`
- `value`: `f32`

**Returns** `bool`

### get

```rust
fn get(&self, name: &str) -> Option<f32>
```

A value of the graph, also one of [`Auto`](auto.md).

**Parameters**

- `name`: `&str`

**Returns** `Option<f32>`

### fire

```rust
fn fire(&mut self, name: &str) -> bool
```

Says that something happens now, such as a jump. Ways with [`Test::Fired`] hear it in the
next tick, and it is forgotten after that. False if the graph has no value with this name.

[`Test::Fired`]: crate::Test::Fired

**Parameters**

- `name`: `&str`

**Returns** `bool`

### state

```rust
fn state(&self, layer: usize) -> Option<&str>
```

The name of the state of a layer. The first one is 0. A state inside of another one has
both names: `Air/Land`.

**Parameters**

- `layer`: `usize`

**Returns** `Option<&str>`

### is_in

```rust
fn is_in(&self, layer: usize, state: &str) -> bool
```

Whether a layer is in a state or in one inside of it: `Air` is also so in `Air/Land`.

**Parameters**

- `layer`: `usize`
- `state`: `&str`

**Returns** `bool`

### mixes

```rust
fn mixes(&self, layer: usize) -> impl Iterator<Item = (usize, f32, f32)> + '_
```

The movements that a layer mixes, how much of each is done, and how much it counts.

**Parameters**

- `layer`: `usize`

**Returns** `impl Iterator<Item = (usize, f32, f32)> + '_`

### stays

```rust
fn stays(&self, layer: usize) -> Option<f32>
```

How many seconds a layer has been in its state.

**Parameters**

- `layer`: `usize`

**Returns** `Option<f32>`

### fades

```rust
fn fades(&self, layer: usize) -> Option<f32>
```

How much of the way from what it did before to what it does now is gone, from 0 to 1.

**Parameters**

- `layer`: `usize`

**Returns** `Option<f32>`

### is_during

```rust
fn is_during(&self, name: &str) -> bool
```

Whether a [moment](moment.md) with an end goes on.

**Parameters**

- `name`: `&str`

**Returns** `bool`

### part

```rust
fn part(&self, layer: usize) -> Option<f32>
```

How much of the movement of a layer is done, from 0 to 1.

**Parameters**

- `layer`: `usize`

**Returns** `Option<f32>`

### seek

```rust
fn seek(&mut self, layer: usize, part: f32)
```

Goes to a place in the movement of a layer, from 0 to 1. Ways that wait for it begin to
count from there.

**Parameters**

- `layer`: `usize`
- `part`: `f32`

### change

```rust
fn change(&mut self, plan: Arc<Plan>)
```

Goes on with another graph, such as the same one after somebody has changed it. Layers go
on in the state with the same name, and values stay as they are. Nothing happens if it is
for another skeleton.

**Parameters**

- `plan`: [`Arc<Plan>`](plan.md)

### motion

```rust
fn motion(&self) -> Option<(usize, f32)>
```

The movement that is seen most, and how much of it is done, from 0 to 1. It is the last
one that was [played](figure.md#play), or else that of the first layer. None if it is that of
the [`Animator`](animator.md).

**Returns** `Option<(usize, f32)>`

### does

```rust
fn does(&self, motion: usize) -> bool
```

Whether it does a movement, in any layer or over them.

**Parameters**

- `motion`: `usize`

**Returns** `bool`

### play

```rust
fn play(&mut self, play: Play<'_>) -> bool
```

Does a movement over everything else, or over a part of the body. Another one for the
same part ends. False if there is no such movement or joint.

**Parameters**

- `play`: [`Play<'_>`](play.md)

**Returns** `bool`

### play_then

```rust
fn play_then(&mut self, play: Play<'_>) -> bool
```

Does a movement after the one that was [played](figure.md#play) last, on the same part of the
body: when that ends, or with [`go_on`](figure.md#go_on) if it is one that repeats. False if
there is none, or if this one is for another part.

**Parameters**

- `play`: [`Play<'_>`](play.md)

**Returns** `bool`

### go_on

```rust
fn go_on(&mut self)
```

Goes on to what comes [after](figure.md#play_then) the movement that was played last. If
nothing does, it ends.

### stop

```rust
fn stop(&mut self)
```

Ends everything that was [played](figure.md#play), softly.

### set_speed

```rust
fn set_speed(&mut self, speed: f32) -> bool
```

Changes how fast the last movement that was [played](figure.md#play) is. False if there is
none.

**Parameters**

- `speed`: `f32`

**Returns** `bool`

### set_feet

```rust
fn set_feet(&mut self, is_on: bool) -> bool
```

Puts the feet on uneven ground, or no longer. It needs the gem for physics, and the model
two legs, see [`Build`](build.md). False if it has none.

**Parameters**

- `is_on`: `bool`

**Returns** `bool`

### has_feet

```rust
fn has_feet(&self) -> bool
```

Whether its feet look for the ground.

**Returns** `bool`

### look_at

```rust
fn look_at(&mut self, goal: Option<Goal>) -> bool
```

Turns the head to something, with some help of neck and chest, or ahead again with None.
It does not turn to what is behind. False without a head.

**Parameters**

- `goal`: [`Option<Goal>`](goal.md)

**Returns** `bool`

### reach

```rust
fn reach(&mut self, hand: &str, goal: Option<Goal>) -> bool
```

Reaches for something with a hand, or lets go with None. `hand` is the name of its joint,
such as `right hand`. What is too far away is only pointed at. False without such a hand.
A foot can do the same: `left foot`.

**Parameters**

- `hand`: `&str`
- `goal`: [`Option<Goal>`](goal.md)

**Returns** `bool`

### reach_turned

```rust
fn reach_turned(&mut self, hand: &str, goal: Option<Goal>, turn: Option<Quat>) -> bool
```

Like [`reach`](figure.md#reach). The hand is also turned with the thing, as `turn` says how
it is turned as seen from there. For a place that is in the world.

**Parameters**

- `hand`: `&str`
- `goal`: [`Option<Goal>`](goal.md)
- `turn`: `Option<Quat>`

**Returns** `bool`

### hit

```rust
fn hit(&mut self, joint: &str, kick: Vec3) -> bool
```

Gives way to a blow and comes back by itself, over whatever it does. The joint is by its
name, and what it hangs on gives way too. `kick` is a speed in the world in m/s: 3 is a push,
and 10 is a hard blow. False if there is no such joint.

**Parameters**

- `joint`: `&str`
- `kick`: `Vec3`

**Returns** `bool`

### hit_at

```rust
fn hit_at(&mut self, place: Position, kick: Vec3)
```

Like [`hit`](figure.md#hit), at a place in the world, such as where a bullet comes in. The part of the
body that is nearest gives way.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `kick`: `Vec3`

### swings

```rust
fn swings(&self) -> usize
```

How many joints [swing](sway.md) by themselves.

**Returns** `usize`

### sway

```rust
fn sway(&mut self, all: &[Sway]) -> usize
```

Lets joints swing by themselves, such as hair, tails and capes: all that the settings name,
and nothing any more without settings. How many there are is told.

**Parameters**

- `all`: [`&[Sway]`](sway.md)

**Returns** `usize`

### velocity

```rust
fn velocity(&self) -> Vec3
```

How fast it goes, in metres per second in the world.

**Returns** `Vec3`

### want

```rust
fn want(&mut self, velocity: Option<Vec3>)
```

Says how fast and where it wants to go, in metres per second in the world, for states that
[choose](does.md#choose) by themselves. The sooner they know, the better they start,
stop and turn. Without it they take the [`Walk`](../ae-gem-physics/walk.md) of the entity or of the one that it is
inside of, or go on as they go.

**Parameters**

- `velocity`: `Option<Vec3>`

### is_down

```rust
fn is_down(&self) -> bool
```

Whether it falls, lies on the ground or gets up.

**Returns** `bool`

### hold

```rust
fn hold(&mut self, pose: &[Spot])
```

Shows a pose and nothing else, each spot seen from the joint above, until
[`let_go`](figure.md#let_go). That is for tools in which a pose is made.

**Parameters**

- `pose`: [`&[Spot]`](spot.md)

### let_go

```rust
fn let_go(&mut self)
```

Does again what it did before [`hold`](figure.md#hold).

### travel

```rust
fn travel(&self) -> Vec3
```

How far the root has gone in the last tick, in metres, seen from the entity, without its
scale. Only movements that travel count.

**Returns** `Vec3`

### turned

```rust
fn turned(&self) -> f32
```

How far the root has turned to its left in the last tick, in radians. Only movements that
travel count.

**Returns** `f32`

### heard

```rust
fn heard(&self) -> &[Arc<str>]
```

The names of the [moments](moment.md) that came in the last tick.

**Returns** `&[Arc<str>]`

### ended

```rust
fn ended(&self) -> &[Arc<str>]
```

The names of the [moments](moment.md) with an end that ended in the last tick, also
because something else began.

**Returns** `&[Arc<str>]`

### is_watched

```rust
fn is_watched(&self) -> bool
```

Whether poses are worked out. Without it only states, moments and ways go on, which costs
very little.

**Returns** `bool`

### set_watched

```rust
fn set_watched(&mut self, is_watched: bool)
```

Says whether anybody needs the pose. A server that never asks where a hand is saves most
of the work.

**Parameters**

- `is_watched`: `bool`

### pace

```rust
fn pace(&self) -> u8
```

Every how many ticks there is a new pose. 1 is the usual.

**Returns** `u8`

### set_pace

```rust
fn set_pace(&mut self, pace: u8)
```

Works out poses less often, for somebody who is far away. States, moments and ways go on
in each tick.

**Parameters**

- `pace`: `u8`

### between

```rust
fn between(&self) -> [u8; 2]
```

How many ticks have gone by since the last pose, and how many are between it and the one
before. What is shown goes from one to the other in the same time.

**Returns** `[u8; 2]`

### poses

```rust
fn poses(&self) -> [&[Spot]; 2]
```

The last two poses, which are those of the last two ticks unless the [pace](figure.md#pace)
is slower. Each spot is seen from the joint above.

**Returns** [`[&[Spot]; 2]`](spot.md)

### pose

```rust
fn pose(&self, into: &mut Vec<Spot>)
```

The places of all joints after the last tick, seen from the model. `into` is emptied
first.

**Parameters**

- `into`: [`&mut Vec<Spot>`](spot.md)

## Traits

`Clone`, `Component`, `Debug`
