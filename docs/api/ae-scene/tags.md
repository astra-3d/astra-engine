---
title: "Tags"
description: "The words on an entity, such as enemy and boss."
kind: "component"
package: "ae-scene"
source: "crates/ae-scene/src/tags.rs"
generated: true
---

# Tags

```rust
use astra_engine::scene::Tags;
```

The words on an entity, such as `enemy` and `boss`. The part [`TAGS`](index.md#tags) of a scene
becomes this. [`Tagged`](tagged.md) finds all entities with a word, without looking at others. It has to be
there before them, as in every application with a [`SceneFileGem`](scenefilegem.md).

```rust
use ae_ecs::prelude::*;
use ae_scene::{Tagged, Tags};

let mut world = World::new();
world.init_resource::<Tagged>();
let wolf = world.spawn(Tags::new(["enemy", "animal"])).id();
let hen = world.spawn(Tags::new(["animal"])).id();
let tagged = world.resource::<Tagged>();
assert!(tagged.all("animal").eq([wolf, hen]));
assert!(tagged.all("enemy").eq([wolf]));
```

## Functions

### new

```rust
fn new<T: Into<String>>(words: impl IntoIterator<Item = T>) -> Self
```

These words, without empty ones and none of them twice.

**Parameters**

- `words`: `impl IntoIterator<Item = T>`

**Returns** `Self`

### has

```rust
fn has(&self, tag: &str) -> bool
```

Whether a word is among them.

**Parameters**

- `tag`: `&str`

**Returns** `bool`

### iter

```rust
fn iter(&self) -> impl Iterator<Item = &str>
```

All of them.

**Returns** `impl Iterator<Item = &str>`

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Eq`, `PartialEq`
