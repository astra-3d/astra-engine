---
title: "Rig"
description: "A Clip on a model."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/clip.rs"
generated: true
---

# Rig

```rust
use ae_gem_animation::Rig;
```

A [`Clip`](clip.md) on a model.

## Functions

| Name | What it does |
|---|---|
| [`below`](#below) | The pose of the movement below, each spot seen from the joint above. |
| [`pose`](#pose) | The pose at a time, each spot seen from the joint above. |
| [`shapes`](#shapes) | How much of each of [`Motions::shapes`](motions.md#shapes) is seen at a time. |
| [`motion`](#motion) | The whole as a movement of the model. |

### below

```rust
fn below(&self, time: f32, into: &mut Vec<Spot>)
```

The pose of the movement below, each spot seen from the joint above. `into` is emptied
first.

**Parameters**

- `time`: `f32`
- `into`: [`&mut Vec<Spot>`](spot.md)

### pose

```rust
fn pose(&self, time: f32, into: &mut Vec<Spot>)
```

The pose at a time, each spot seen from the joint above. `into` is emptied first.

**Parameters**

- `time`: `f32`
- `into`: [`&mut Vec<Spot>`](spot.md)

### shapes

```rust
fn shapes(&self, time: f32, into: &mut Vec<f32>)
```

How much of each of [`Motions::shapes`](motions.md#shapes) is seen at a time. `into` is emptied first.

**Parameters**

- `time`: `f32`
- `into`: `&mut Vec<f32>`

### motion

```rust
fn motion(&self, name: String) -> Motion
```

The whole as a movement of the model.

**Parameters**

- `name`: `String`

**Returns** [`Motion`](motion.md)
