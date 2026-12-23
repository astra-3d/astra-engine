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

## Traits

`Clone`, `Debug`, `Deserialize`, `PartialEq`, `Serialize`
