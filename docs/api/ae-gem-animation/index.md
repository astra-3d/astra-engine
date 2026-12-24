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

Nothing here draws. A server can ask where a hand is with [`Animator::pose`](animator.md#pose).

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
| [`Gait`](gait.md) | Chooses between three movements by how fast the entity goes over the ground, and does them as fast as their feet have to be. |
| [`Goes`](goes.md) | How fast an entity goes over the ground. |
| [`Joint`](joint.md) | A joint of a skeleton. |
| [`Motion`](motion.md) | A movement, such as a walk. |
| [`Motions`](motions.md) | The skeleton and the movements in a file. |
| [`Spot`](spot.md) | A place, a turn and a size, seen from the joint above. |

## Enums

| Name | What it is |
|---|---|
| [`MotionsError`](motionserror.md) | Why movements could not be read. |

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

### SAMPLES

```rust
const SAMPLES: f32 = 30.0;
```

How often a movement is sampled when it is read, in a second.
