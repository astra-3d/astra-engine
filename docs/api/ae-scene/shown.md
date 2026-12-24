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

| Name | What it does |
|---|---|
| [`entity`](#entity) | The entity of an object, if the object is on. |
| [`folder`](#folder) | The folder in which the paths of files begin. |
| [`file`](#file) | The scene that is shown, with the objects of all [patterns](patterns.md) in it. |
| [`shared`](#shared) | The same as [`file`](shown.md#file), to keep it. |
| [`source`](#source) | The scene as it was given to [`show`](index.md#show), with links to patterns. |
| [`origin`](#origin) | The object of the [source](shown.md#source) that an object belongs to. |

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

The scene that is shown, with the objects of all [patterns](patterns.md) in it.

**Returns** [`&SceneFile`](scenefile.md)

### shared

```rust
fn shared(&self) -> Arc<SceneFile>
```

The same as [`file`](shown.md#file), to keep it.

**Returns** [`Arc<SceneFile>`](scenefile.md)

### source

```rust
fn source(&self) -> &SceneFile
```

The scene as it was given to [`show`](index.md#show), with links to patterns.

**Returns** [`&SceneFile`](scenefile.md)

### origin

```rust
fn origin(&self, id: ObjectId) -> ObjectId
```

The object of the [source](shown.md#source) that an object belongs to. That is itself,
unless it comes from a pattern.

**Parameters**

- `id`: [`ObjectId`](objectid.md)

**Returns** [`ObjectId`](objectid.md)

## Traits

`Component`, `Default`, `Resource`
