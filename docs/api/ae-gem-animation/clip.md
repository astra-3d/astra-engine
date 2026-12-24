---
title: "Clip"
description: "A movement that was made in the editor, as its file has it."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/clip.rs"
generated: true
---

# Clip

```rust
use ae_gem_animation::Clip;
```

A movement that was made in the editor, as its file has it.

## Fields

### model

`String`

The model that it was made for, by its path in the project. Other people can do it too,
like all movements.

### over

`String`

The movement of the model that it changes. Without one it changes how the model stands.

### seconds

`f32`

How long it takes.

### repeats

`bool`

It goes on at its beginning after its end, so curves do so too.

### joints

[`BTreeMap<String, Moves>`](moves.md)

By the names of joints. A turn is seen from the joint itself.

### handles

[`BTreeMap<String, Moves>`](moves.md)

Hands and feet that are held at places, whatever the rest of the body does: those of
[`HANDLES`](index.md#handles). Arms and legs bend for that. A turn is seen from the model.

### shapes

[`BTreeMap<String, Vec<Key<f32>>>`](key.md)

By the names of shapes of the face, see [`Motions::shape`](motions.md#shape). They are added to those of the
movement below.

## Functions

| Name | What it does |
|---|---|
| [`read`](#read) | Reads a `.aclip` file. |
| [`from_text`](#from_text) | The clip in a text. |
| [`to_text`](#to_text) | The text of its file. |
| [`round`](#round) | How long a round is, if it repeats. |
| [`rig`](#rig) | Finds everything that it names in a model. |

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, ClipError>
```

Reads a `.aclip` file.

#### Errors

If it cannot be read or is not a clip.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, ClipError>`](cliperror.md)

### from_text

```rust
fn from_text(text: &str) -> Result<Self, ClipError>
```

The clip in a text.

#### Errors

If it is not one.

**Parameters**

- `text`: `&str`

**Returns** [`Result<Self, ClipError>`](cliperror.md)

### to_text

```rust
fn to_text(&self) -> String
```

The text of its file.

**Returns** `String`

### round

```rust
fn round(&self) -> Option<f32>
```

How long a round is, if it repeats.

**Returns** `Option<f32>`

### rig

```rust
fn rig<'a>(self: &'a Self, motions: &'a Motions) -> Result<Rig<'a>, ClipError>
```

Finds everything that it names in a model.

#### Errors

If something is not there.

**Parameters**

- `motions`: [`&'a Motions`](motions.md)

**Returns** [`Result<Rig<'a>, ClipError>`](rig.md)

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
