---
title: "Object"
description: "A thing in a scene."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/file.rs"
generated: true
---

# Object

```rust
use astra_engine_client::scene::Object;
```

A thing in a scene.

## Fields

### id

[`ObjectId`](objectid.md)

Its name in the file, which nothing else has.

### name

`String`

Its name for people.

### parent

[`Option<ObjectId>`](objectid.md)

What it belongs to and moves with.

### off

`bool`

Turned off, it and its children are not in the world.

### place

[`Place`](place.md)

Where it is.

### pattern

`Option<String>`

The file of the [pattern](patterns.md) that it is made from, as a path in the
project. Its own parts then hold only what is different.

### parts

[`Vec<Part>`](part.md)

What it is.

## Functions

### part

```rust
fn part(&self, kind: &str) -> Option<&Part>
```

Its part of a kind.

**Parameters**

- `kind`: `&str`

**Returns** [`Option<&Part>`](part.md)

### over

```rust
fn over(&self, pattern: &Object) -> Self
```

This link with everything that it has not set itself from the first object of its
pattern. Its name and its place are its own.

**Parameters**

- `pattern`: [`&Object`](object.md)

**Returns** `Self`

### own_part

```rust
fn own_part(&mut self, kind: &str, pattern: Option<&Object>) -> Option<&mut Part>
```

Its part of a kind, to change it. A link gets one of its own to begin with, if only its
`pattern` has it: what is set there goes over that of the pattern.

**Parameters**

- `kind`: `&str`
- `pattern`: [`Option<&Object>`](object.md)

**Returns** [`Option<&mut Part>`](part.md)

## Traits

`Clone`, `Debug`, `Deserialize`, `PartialEq`, `Serialize`
