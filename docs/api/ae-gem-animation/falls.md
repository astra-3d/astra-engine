---
title: "Falls"
description: "On a character that physics moves, limb by limb."
kind: "component"
package: "ae-gem-animation"
source: "gems/animation/shared/src/fall.rs"
generated: true
---

# Falls

```rust
use ae_gem_animation::Falls;
```

On a character that physics moves, limb by limb. Insert it to let somebody fall, and use
[`Falls::get_up`](falls.md#get_up) to end it. It needs a [`Figure`](figure.md), and a model that is built like a
[person](build.md#is_person).

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Falls as it goes, and gets some speed in m/s in addition, such as from a blow. |
| [`is_at_rest`](#is_at_rest) | Whether it lies still. |
| [`get_up`](#get_up) | Gets up, and is back in its movement after some seconds. |
| [`bodies`](#bodies) | The bodies of physics that stand for its limbs. |

### new

```rust
fn new(kick: Vec3) -> Self
```

Falls as it goes, and gets some speed in m/s in addition, such as from a blow.

**Parameters**

- `kick`: `Vec3`

**Returns** `Self`

### is_at_rest

```rust
fn is_at_rest(&self) -> bool
```

Whether it lies still.

**Returns** `bool`

### get_up

```rust
fn get_up(&mut self, seconds: f32)
```

Gets up, and is back in its movement after some seconds.

**Parameters**

- `seconds`: `f32`

### bodies

```rust
fn bodies(&self) -> impl Iterator<Item = Entity> + '_
```

The bodies of physics that stand for its limbs. Push one of them to push the limb.

**Returns** `impl Iterator<Item = Entity> + '_`

## Traits

`Clone`, `Component`, `Debug`, `Default`
