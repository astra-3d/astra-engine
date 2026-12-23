---
title: "Relief"
description: "The heights of the pages that are loaded."
kind: "resource"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/relief.rs"
generated: true
---

# Relief

```rust
use ae_gem_terrain::Relief;
```

The heights of the pages that are loaded.

Answers come from the finest page there is at a place, and from the same triangles that
are drawn close by. Load level 0 where the rules of a game depend on them: a client may
have less detail than a server, and get other answers.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | No land yet. |
| [`insert`](#insert) | Adds a page, or replaces it. |
| [`remove`](#remove) | Forgets a page. |
| [`height`](#height) | The height of the ground in metres. |
| [`cast`](#cast) | The first place where a ray meets the ground, at most `reach` metres away. |

### new

```rust
fn new(scale: Scale) -> Self
```

No land yet.

**Parameters**

- `scale`: [`Scale`](scale.md)

**Returns** `Self`

### insert

```rust
fn insert(&mut self, id: PageId, page: &Page)
```

Adds a page, or replaces it.

**Parameters**

- `id`: [`PageId`](pageid.md)
- `page`: [`&Page`](page.md)

### remove

```rust
fn remove(&mut self, id: PageId) -> bool
```

Forgets a page. Returns whether it was there.

**Parameters**

- `id`: [`PageId`](pageid.md)

**Returns** `bool`

### height

```rust
fn height(&self, position: Position) -> Option<f32>
```

The height of the ground in metres. None where nothing is loaded.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)

**Returns** `Option<f32>`

### cast

```rust
fn cast(&self, from: Position, direction: Vec3, reach: f32) -> Option<Position>
```

The first place where a ray meets the ground, at most `reach` metres away. A ray that
starts below the ground does not meet it from there.

For what is under the pointer, take the direction from `Camera::ray`.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `direction`: `Vec3`
- `reach`: `f32`

**Returns** [`Option<Position>`](../ae-world/position.md)

## Traits

`Clone`, `Component`, `Debug`, `Resource`
