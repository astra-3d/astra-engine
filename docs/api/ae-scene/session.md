---
title: "Session"
description: "A game as it is at a moment: which objects of the scene are gone or different, and what was made since."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/session.rs"
generated: true
---

# Session

```rust
use astra_engine::scene::Session;
```

A game as it is at a moment: which objects of the scene are gone or different, and what was made
since. [`Session::of`](session.md#of) takes it from a world, and [`resume`](session.md#resume) goes on with it.

## Functions

### of

```rust
fn of(world: &mut World, more: EntityHashMap<More>) -> Self
```

What there is now. `more` is what others know about each entity.

**Parameters**

- `world`: `&mut World`
- `more`: [`EntityHashMap<More>`](index.md#more)

**Returns** `Self`

### resume

```rust
fn resume(
    self,
    world: &mut World,
    file: &SceneFile,
    more: impl FnMut(&mut World, Entity, More),
)
```

Shows a scene and makes everything as it was. What others know is given back to `more`,
for each entity that has something.

**Parameters**

- `world`: `&mut World`
- `file`: [`&SceneFile`](scenefile.md)
- `more`: [`impl FnMut(&mut World, Entity, More)`](index.md#more)

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
