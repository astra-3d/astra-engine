---
title: "Motions"
description: "The skeleton and the movements in a file."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/motions.rs"
generated: true
---

# Motions

```rust
use ae_gem_animation::Motions;
```

The skeleton and the movements in a file.

## Fields

### joints

[`Vec<Joint>`](joint.md)

Parents come before their children.

### all

[`Vec<Motion>`](motion.md)

In the order of the file.

### build

[`Build`](build.md)

Which joint is which part of the body.

## Functions

| Name | What it does |
|---|---|
| [`under`](#under) | A joint and all that hang on it, by its number. |
| [`borrow`](#borrow) | Takes over all movements of another skeleton. |
| [`borrow_file`](#borrow_file) | Takes over all movements of another file, see [`borrow`](motions.md#borrow). |
| [`read`](#read) | Reads the skeleton and the movements of a `.gltf` or `.glb` file. |
| [`size`](#size) | The longest side of a box around the skeleton, in metres. |
| [`find`](#find) | The number of a movement. |
| [`joint`](#joint) | The number of a joint, by its name in the file. |
| [`spot`](#spot) | The spot of one joint at a part of a movement, from 0 to 1, seen from the joint above. |
| [`below`](#below) | A joint and all that hang on it. |
| [`sample`](#sample) | The spots of all joints at a part of a movement, from 0 to 1, each seen from the joint above. |
| [`stand`](#stand) | Changes spots that are seen from the joint above into ones seen from the model. |

### under

```rust
fn under(&self, joint: usize) -> Range<usize>
```

A joint and all that hang on it, by its number.

**Parameters**

- `joint`: `usize`

**Returns** `Range<usize>`

### borrow

```rust
fn borrow(&mut self, other: &Self, from: &str) -> Result<(), MotionsError>
```

Takes over all movements of another skeleton. That one may be larger, have other
proportions, and joints with other names, as long as both are people. Everybody else
needs a skeleton with the same names.

They come after the own ones. `from` tells them apart: the name `Walk` finds an own one
first, and `mannequin:Walk` the one that was lent from `mannequin`.

#### Errors

If the skeletons are not alike.

**Parameters**

- `other`: `&Self`
- `from`: `&str`

**Returns** [`Result<(), MotionsError>`](motionserror.md)

### borrow_file

```rust
fn borrow_file(&mut self, file: &Path) -> Result<(), MotionsError>
```

Takes over all movements of another file, see [`borrow`](motions.md#borrow). They are known by
the name of the file without its ending.

#### Errors

If the file cannot be read, or its skeleton is not alike.

**Parameters**

- `file`: `&Path`

**Returns** [`Result<(), MotionsError>`](motionserror.md)

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, MotionsError>
```

Reads the skeleton and the movements of a `.gltf` or `.glb` file.

A joint that grows by another amount in each direction grows by their middle in all.

#### Errors

If the file cannot be read or is damaged.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, MotionsError>`](motionserror.md)

### size

```rust
fn size(&self) -> f32
```

The longest side of a box around the skeleton, in metres.

**Returns** `f32`

### find

```rust
fn find(&self, name: &str) -> Option<usize>
```

The number of a movement. Large and small letters do not matter, and neither does what
some programs write in front, as in `Armature|Walk`. One that was
[borrowed](motions.md#borrow) is also found with its file, as in `mannequin:Walk`.

**Parameters**

- `name`: `&str`

**Returns** `Option<usize>`

### joint

```rust
fn joint(&self, name: &str) -> Option<usize>
```

The number of a joint, by its name in the file. Or by what it is, which is the same for
every [person](build.md): `hips`, `upper body`, `chest`, `neck`, `head`, and with `left` or
`right` in front `shoulder`, `arm`, `forearm`, `hand`, `leg`, `shin`, `foot` and `toes`.

**Parameters**

- `name`: `&str`

**Returns** `Option<usize>`

### spot

```rust
fn spot(&self, motion: usize, joint: usize, part: f32) -> Spot
```

The spot of one joint at a part of a movement, from 0 to 1, seen from the joint above.

**Parameters**

- `motion`: `usize`
- `joint`: `usize`
- `part`: `f32`

**Returns** [`Spot`](spot.md)

### below

```rust
fn below(&self, name: &str) -> Option<Range<usize>>
```

A joint and all that hang on it. They follow each other in the list.

**Parameters**

- `name`: `&str`

**Returns** `Option<Range<usize>>`

### sample

```rust
fn sample(&self, motion: usize, part: f32, into: &mut Vec<Spot>)
```

The spots of all joints at a part of a movement, from 0 to 1, each seen from the joint
above. `into` is emptied first.

**Parameters**

- `motion`: `usize`
- `part`: `f32`
- `into`: [`&mut Vec<Spot>`](spot.md)

### stand

```rust
fn stand(&self, spots: &mut [Spot])
```

Changes spots that are seen from the joint above into ones seen from the model.

**Parameters**

- `spots`: [`&mut [Spot]`](spot.md)

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
