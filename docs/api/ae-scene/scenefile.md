---
title: "SceneFile"
description: "A scene: objects, in the order in which people see them."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/file.rs"
generated: true
---

# SceneFile

```rust
use astra_engine_client::scene::SceneFile;
```

A scene: objects, in the order in which people see them.

## Constants

### EXTENSION

```rust
const EXTENSION: &'static str = "ascene";
```

The ending of scene files.

## Functions

| Name | What it does |
|---|---|
| [`read`](#read) | Reads a file and checks everything in it. |
| [`write`](#write) | Writes a file. |
| [`to_text`](#to_text) | The text of a file. |
| [`from_text`](#from_text) | The scene in the text of a file. |
| [`objects`](#objects) | All objects, in their order. |
| [`get`](#get) | An object. |
| [`get_mut`](#get_mut) | An object, to change it. |
| [`add`](#add) | Adds an object after all others, or as the last child of a parent. |
| [`free_name`](#free_name) | A name like this one that no child of `parent` has yet, by a number at its end. |
| [`is_in`](#is_in) | Whether an object is `other` or somewhere inside of it. |
| [`with_children`](#with_children) | These objects and everything inside of them. |
| [`roots_of`](#roots_of) | Those of these objects that are not inside of another one of them, in their order. |
| [`remove`](#remove) | Removes objects and everything inside of them. |
| [`part_of`](#part_of) | These objects with everything inside of them, as a scene of their own. |
| [`add_all`](#add_all) | Adds everything of another scene, and says which objects are new and not inside of another new one. |
| [`put`](#put) | Gives objects another parent, before one of its children or at the end. |
| [`in_world`](#in_world) | Where an object is in the world. |
| [`place_in_world`](#place_in_world) | Puts an object at a place in the world, whatever its parent is. |
| [`tree`](#tree) | Every object with its depth, where it is in the world, and whether it is on, parents before their children and children in their order. |
| [`has_links`](#has_links) | Whether links to patterns are in it. |
| [`to_pattern`](#to_pattern) | Takes an object with everything inside of it out, as a pattern that begins in the middle of its own world. |
| [`link`](#link) | Lets an object be a link to a pattern. |
| [`unlink`](#unlink) | Makes a link into ordinary objects, which no longer follow the pattern. |

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, SceneError>
```

Reads a file and checks everything in it.

#### Errors

If it cannot be read or makes no sense.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, SceneError>`](sceneerror.md)

### write

```rust
fn write(&self, path: impl AsRef<Path>) -> Result<(), SceneError>
```

Writes a file. A crash in the middle leaves the old one as it was.

#### Errors

If it cannot be written.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<(), SceneError>`](sceneerror.md)

### to_text

```rust
fn to_text(&self) -> String
```

The text of a file.

**Returns** `String`

### from_text

```rust
fn from_text(text: &str) -> Result<Self, SceneError>
```

The scene in the text of a file.

#### Errors

If the text is not a scene or makes no sense.

**Parameters**

- `text`: `&str`

**Returns** [`Result<Self, SceneError>`](sceneerror.md)

### objects

```rust
fn objects(&self) -> &[Object]
```

All objects, in their order.

**Returns** [`&[Object]`](object.md)

### get

```rust
fn get(&self, id: ObjectId) -> Option<&Object>
```

An object.

**Parameters**

- `id`: [`ObjectId`](objectid.md)

**Returns** [`Option<&Object>`](object.md)

### get_mut

```rust
fn get_mut(&mut self, id: ObjectId) -> Option<&mut Object>
```

An object, to change it. Its parent is changed with [`put`](scenefile.md#put).

**Parameters**

- `id`: [`ObjectId`](objectid.md)

**Returns** [`Option<&mut Object>`](object.md)

### add

```rust
fn add(&mut self, name: &str, parent: Option<ObjectId>, parts: Vec<Part>) -> ObjectId
```

Adds an object after all others, or as the last child of a parent.

**Parameters**

- `name`: `&str`
- `parent`: [`Option<ObjectId>`](objectid.md)
- `parts`: [`Vec<Part>`](part.md)

**Returns** [`ObjectId`](objectid.md)

### free_name

```rust
fn free_name(&self, name: &str, parent: Option<ObjectId>) -> String
```

A name like this one that no child of `parent` has yet, by a number at its end.

**Parameters**

- `name`: `&str`
- `parent`: [`Option<ObjectId>`](objectid.md)

**Returns** `String`

### is_in

```rust
fn is_in(&self, id: ObjectId, other: ObjectId) -> bool
```

Whether an object is `other` or somewhere inside of it.

**Parameters**

- `id`: [`ObjectId`](objectid.md)
- `other`: [`ObjectId`](objectid.md)

**Returns** `bool`

### with_children

```rust
fn with_children(&self, ids: &[ObjectId]) -> HashSet<ObjectId>
```

These objects and everything inside of them.

**Parameters**

- `ids`: [`&[ObjectId]`](objectid.md)

**Returns** [`HashSet<ObjectId>`](objectid.md)

### roots_of

```rust
fn roots_of(&self, ids: &[ObjectId]) -> Vec<ObjectId>
```

Those of these objects that are not inside of another one of them, in their order.

**Parameters**

- `ids`: [`&[ObjectId]`](objectid.md)

**Returns** [`Vec<ObjectId>`](objectid.md)

### remove

```rust
fn remove(&mut self, ids: &[ObjectId])
```

Removes objects and everything inside of them.

**Parameters**

- `ids`: [`&[ObjectId]`](objectid.md)

### part_of

```rust
fn part_of(&self, ids: &[ObjectId]) -> Self
```

These objects with everything inside of them, as a scene of their own.

**Parameters**

- `ids`: [`&[ObjectId]`](objectid.md)

**Returns** `Self`

### add_all

```rust
fn add_all(&mut self, other: &Self, parent: Option<ObjectId>) -> Vec<ObjectId>
```

Adds everything of another scene, and says which objects are new and not inside of
another new one.

**Parameters**

- `other`: `&Self`
- `parent`: [`Option<ObjectId>`](objectid.md)

**Returns** [`Vec<ObjectId>`](objectid.md)

### put

```rust
fn put(
    &mut self,
    ids: &[ObjectId],
    parent: Option<ObjectId>,
    before: Option<ObjectId>,
) -> bool
```

Gives objects another parent, before one of its children or at the end. They stay where
they are in the world. Returns whether that was possible: nothing can be inside of
itself.

**Parameters**

- `ids`: [`&[ObjectId]`](objectid.md)
- `parent`: [`Option<ObjectId>`](objectid.md)
- `before`: [`Option<ObjectId>`](objectid.md)

**Returns** `bool`

### in_world

```rust
fn in_world(&self, id: ObjectId) -> Affine3A
```

Where an object is in the world.

**Parameters**

- `id`: [`ObjectId`](objectid.md)

**Returns** `Affine3A`

### place_in_world

```rust
fn place_in_world(&mut self, id: ObjectId, world: Affine3A)
```

Puts an object at a place in the world, whatever its parent is.

**Parameters**

- `id`: [`ObjectId`](objectid.md)
- `world`: `Affine3A`

### tree

```rust
fn tree(&self) -> Vec<Branch<'_>>
```

Every object with its depth, where it is in the world, and whether it is on, parents
before their children and children in their order.

**Returns** [`Vec<Branch<'_>>`](branch.md)

### has_links

```rust
fn has_links(&self) -> bool
```

Whether links to patterns are in it.

**Returns** `bool`

### to_pattern

```rust
fn to_pattern(&self, id: ObjectId) -> Option<Self>
```

Takes an object with everything inside of it out, as a pattern that begins in the middle
of its own world. Links to things outside of it are left out.

**Parameters**

- `id`: [`ObjectId`](objectid.md)

**Returns** `Option<Self>`

### link

```rust
fn link(&mut self, id: ObjectId, path: &str)
```

Lets an object be a link to a pattern. What was inside of it and its parts go.

**Parameters**

- `id`: [`ObjectId`](objectid.md)
- `path`: `&str`

### unlink

```rust
fn unlink(&mut self, id: ObjectId, pattern: &Self)
```

Makes a link into ordinary objects, which no longer follow the pattern.

**Parameters**

- `id`: [`ObjectId`](objectid.md)
- `pattern`: `&Self`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
