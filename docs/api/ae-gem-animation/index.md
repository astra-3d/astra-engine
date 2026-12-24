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
| [`Animate`](animate.md) | When movements begin and end, near the end of each tick. |
| [`AnimationGem`](animationgem.md) | Lets entities do the movements of their models. |
| [`Animator`](animator.md) | The movement of an entity. |
| [`Figure`](figure.md) | A character with a [`Graph`](graph.md), or one that does several things at the same time. |
| [`Gait`](gait.md) | Chooses between three movements by how fast the entity goes over the ground, and does them as fast as their feet have to be. |
| [`Goes`](goes.md) | How fast an entity goes over the ground. |
| [`Graph`](graph.md) | A graph as in its file, which is JSON and ends in `.agraph`. |
| [`GraphValue`](graphvalue.md) | A number with a name. |
| [`Joint`](joint.md) | A joint of a skeleton. |
| [`Layer`](layer.md) | States of which one is on at a time, for the body or a part of it. |
| [`Moment`](moment.md) | A place in a movement with a name, such as where a foot comes down. |
| [`Motion`](motion.md) | A movement, such as a walk. |
| [`Motions`](motions.md) | The skeleton and the movements in a file. |
| [`Plan`](plan.md) | A graph that fits to the movements of a model. |
| [`Play`](play.md) | A movement that is played over whatever a character does, for [`Figure::play`](figure.md#play). |
| [`Spot`](spot.md) | A place, a turn and a size, seen from the joint above. |
| [`State`](state.md) | Something that a character does until a way leads to another state. |
| [`Way`](way.md) | A way from one state to another. |

## Enums

| Name | What it is |
|---|---|
| [`Auto`](auto.md) | Values that nobody has to set. |
| [`Does`](does.md) | The movements of a state. |
| [`GraphError`](grapherror.md) | Why a graph could not be used. |
| [`MotionsError`](motionserror.md) | Why movements could not be read. |
| [`Much`](much.md) | A number, or the name of a value. |
| [`Test`](test.md) | Something that has to be so. |

## Functions

### seconds

```rust
fn seconds(time: &TickTime) -> f64
```

The seconds of the game after the last tick.

**Parameters**

- `time`: [`&TickTime`](../ae-app/ticktime.md)

**Returns** `f64`

## Constants

### MOST_MIXED

```rust
const MOST_MIXED: usize = 12;
```

The most movements that one state can mix.

### SAMPLES

```rust
const SAMPLES: f32 = 30.0;
```

How often a movement is sampled when it is read, in a second.
