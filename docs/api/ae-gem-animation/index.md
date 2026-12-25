---
title: "ae-gem-animation"
description: "Skeletons, movements from glTF files, and who does which of them, on servers too."
source: "gems/animation/shared"
generated: true
---

# ae-gem-animation

Skeletons, movements from glTF files, and who does which of them.

[`Motions`](motions.md) are the movements in a file. An [`Animator`](animator.md) says which one an entity does, since
when and how fast. A [`Gait`](gait.md) chooses between standing, walking and running by how fast the
entity goes, so that feet do not slide.

A [`Figure`](figure.md) does more, and is worked out on the CPU: what a [`Graph`](graph.md) with states says,
different things with different parts of the body, and movements over all of that.

A [`Face`](face.md) has shapes that blend, such as a smile.

Nothing here draws. A server can ask where a hand is with [`Animator::pose`](animator.md#pose) and
[`Figure::pose`](figure.md#pose).

## Time

Movements follow the ticks. They wait while the game is paused, and are slow in slow motion.

## Network

Nothing is sent yet. Every movement is known by its file, its number and the tick in which it
began, so that is all there will be to send.

## Structs

| Name | What it is |
|---|---|
| [`Act`](act.md) | A movement for [`Animated::animate`](animated.md#animate). |
| [`Aim`](aim.md) | Where a movement has to bring the body, such as the edge of a wall that it climbs. |
| [`Animate`](animate.md) | When movements begin and end, near the end of each tick. |
| [`AnimationGem`](animationgem.md) | Lets entities do the movements of their models. |
| [`Animator`](animator.md) | The movement of an entity. |
| [`Breeze`](breeze.md) | The wind, for everything that [swings](sway.md). |
| [`Build`](build.md) | The parts of a body that is built like that of a person. |
| [`Clip`](clip.md) | A movement that was made in the editor, as its file has it. |
| [`Course`](course.md) | What a value is in the course of a movement. |
| [`Curve`](curve.md) | How much of a shape is seen in the course of a movement. |
| [`Face`](face.md) | The shapes of an entity with an [`Animator`](animator.md) whose model has some. |
| [`Falls`](falls.md) | On a character that physics moves, limb by limb. |
| [`Figure`](figure.md) | A character with a [`Graph`](graph.md), or one that does several things at the same time. |
| [`Gait`](gait.md) | Chooses between three movements by how fast the entity goes over the ground, and does them as fast as their feet have to be. |
| [`Goes`](goes.md) | How fast an entity goes over the ground. |
| [`Graph`](graph.md) | A graph as in its file, which is JSON and ends in `.agraph`. |
| [`GraphValue`](graphvalue.md) | A number with a name. |
| [`Happened`](happened.md) | What scripts hear when a [moment](moment.md) of a graph comes, such as a foot that comes down. |
| [`Held`](held.md) | On an entity that is held by a joint of a character, such as a sword in a hand. |
| [`Joint`](joint.md) | A joint of a skeleton. |
| [`Key`](key.md) | A value at a time. |
| [`Layer`](layer.md) | What the body or a part of it does. |
| [`Limb`](limb.md) | An arm or a leg. |
| [`Machine`](machine.md) | States of which one is on at a time, and the ways between them. |
| [`Moment`](moment.md) | A place in a movement with a name, such as where a foot comes down, or a time from one place to another, such as while a sword can hurt. |
| [`Motion`](motion.md) | A movement, such as a walk. |
| [`Motions`](motions.md) | The skeleton and the movements in a file. |
| [`Moves`](moves.md) | How something is turned and moved, from key to key. |
| [`Performance`](performance.md) | What somebody does at a moment, see [`perform`](index.md#perform). |
| [`Plan`](plan.md) | A graph that fits to the movements of a model. |
| [`Play`](play.md) | A movement that is played over whatever a character does, for [`Figure::play`](figure.md#play). |
| [`Rig`](rig.md) | A [`Clip`](clip.md) on a model. |
| [`Spot`](spot.md) | A place, a turn and a size, seen from the joint above. |
| [`State`](state.md) | Something that a character does until a way leads to another state. |
| [`Sway`](sway.md) | How joints swing that hang on a body. |
| [`Sways`](sways.md) | On a model whose hair, tail or cape swings. |
| [`Track`](track.md) | How one joint moves. |
| [`Way`](way.md) | A way from one state to another. |

## Enums

| Name | What it is |
|---|---|
| [`Auto`](auto.md) | Values that nobody has to set. |
| [`ClipError`](cliperror.md) | Why a clip could not be used. |
| [`Does`](does.md) | The movements of a state. |
| [`Goal`](goal.md) | Something to look at or to reach for. |
| [`GraphError`](grapherror.md) | Why a graph could not be used. |
| [`How`](how.md) | How a value goes on from a key to the next one. |
| [`MotionsError`](motionserror.md) | Why movements could not be read. |
| [`Much`](much.md) | A number, or the name of a value. |
| [`Test`](test.md) | Something that has to be so. |

## Traits

| Name | What it is |
|---|---|
| [`Animated`](animated.md) | Movements for [`Me`](../ae-script/me.md), for objects with the part `Animation`. |
| [`Keyed`](keyed.md) | A value that can have keys. |

## Functions

### at

```rust
fn at<T: Keyed>(keys: &[Key<T>], time: f32, round: Option<f32>) -> Option<T>
```

The value at a time. The keys are in the order of their times. `round` is how long the whole
takes if it begins again at its end: then a curve goes on smoothly from the last key to the
first one, if they are at both ends and have the same value.

None without keys.

**Parameters**

- `keys`: [`&[Key<T>]`](key.md)
- `time`: `f32`
- `round`: `Option<f32>`

**Returns** `Option<T>`

### change_graph

```rust
fn change_graph(world: &mut World, file: &str, graph: &Graph) -> Result<(), GraphError>
```

Gives another graph to all who do what this file of the project says, as if it had been
changed. They go on in the states in which they are. That is how an editor shows a change
at once.

#### Errors

If the graph does not fit to one of their models. Those keep what they have.

**Parameters**

- `world`: `&mut World`
- `file`: `&str`
- `graph`: [`&Graph`](graph.md)

**Returns** [`Result<(), GraphError>`](grapherror.md)

### handle

```rust
fn handle(motions: &Motions, name: &str) -> Option<Limb>
```

The arm or leg that a handle holds.

**Parameters**

- `motions`: [`&Motions`](motions.md)
- `name`: `&str`

**Returns** [`Option<Limb>`](limb.md)

### leave

```rust
fn leave(world: &mut World, entity: Entity, fade: f32)
```

Lets an entity go back to what it did before [`perform`](index.md#perform), in some seconds.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `fade`: `f32`

### leave_face

```rust
fn leave_face(world: &mut World, entity: Entity, motion: &str, fade: f32)
```

Gives the shapes of a movement back that only the face did, in some seconds.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `motion`: `&str`
- `fade`: `f32`

### perform

```rust
fn perform(world: &mut World, entity: Entity, does: Performance<'_>) -> bool
```

Lets an entity do a movement at exactly this time of it. Call it in each tick before
[`Animate`](animate.md), and [`leave`](index.md#leave) afterwards. A movement that does not repeat is left
at its end by itself. False if there is no such movement.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `does`: [`Performance<'_>`](performance.md)

**Returns** `bool`

### perform_face

```rust
fn perform_face(world: &mut World, entity: Entity, does: Performance<'_>) -> bool
```

Lets only the face do a movement, whatever the body does, like [`perform`](index.md#perform). False if the model
has no shapes, or no such movement.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `does`: [`Performance<'_>`](performance.md)

**Returns** `bool`

### seconds

```rust
fn seconds(time: &TickTime) -> f64
```

The seconds of the game after the last tick.

**Parameters**

- `time`: [`&TickTime`](../ae-app/ticktime.md)

**Returns** `f64`

### set

```rust
fn set<T: Keyed>(keys: &mut Vec<Key<T>>, time: f32, to: T)
```

Sets the value at a time: that of the key that is there, or a new one goes on like the one
before it.

**Parameters**

- `keys`: [`&mut Vec<Key<T>>`](key.md)
- `time`: `f32`
- `to`: `T`

## Constants

### ANIMATION

```rust
const ANIMATION: &str = "animation";
```

The key of the part that lets a model move.

### CLIP

```rust
const CLIP: &str = "aclip";
```

The ending of files with a [`Clip`](clip.md).

### FALLING

```rust
const FALLING: u32 = _;
```

The bodies of those who fall are in this layer. They do not touch each other, which keeps
thighs from pushing hips away.

### HANDLES

```rust
const HANDLES: [&str; 4] = _;
```

The names of what can be held at a place, see [`Clip::handles`](clip.md#handles).

### HELD

```rust
const HELD: &str = "held";
```

The key of the part that puts an object into a hand.

### MOST_MIXED

```rust
const MOST_MIXED: usize = 12;
```

The most movements that one state can mix.

### SAME

```rust
const SAME: f32 = 0.004;
```

Keys that are not further from each other than this, in seconds, are at the same time.

### SAMPLES

```rust
const SAMPLES: f32 = 30.0;
```

How often a movement is sampled when it is read, in a second.

### SWINGS

```rust
const SWINGS: &str = "swings";
```

The key of the part that lets hair, tails and capes swing.
