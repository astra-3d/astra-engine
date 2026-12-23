---
title: "Shown"
description: "Which entities show has made, and from what."
kind: "resource"
package: "ae-scene"
source: "crates/ae-scene/src/shown.rs"
generated: true
---

# Shown

```rust
use astra_engine_client::scene::Shown;
```

Which entities [`show`](index.md#show) has made, and from what.

## Functions

### entity

```rust
fn entity(&self, id: ObjectId) -> Option<Entity>
```

The entity of an object, if the object is on.

**Parameters**

- `id`: [`ObjectId`](objectid.md)

**Returns** `Option<Entity>`

### folder

```rust
fn folder(&self) -> &Path
```

The folder in which the paths of files begin.

**Returns** `&Path`

### file

```rust
fn file(&self) -> &SceneFile
```

The scene that is shown.

**Returns** [`&SceneFile`](scenefile.md)

## Traits

`Component`, `Default`, `Resource`
