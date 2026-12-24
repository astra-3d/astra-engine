---
title: "Who"
description: "An object of the scene."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Who

```rust
use ae_gem_film::Who;
```

An object of the scene.

It is found by its number. If that one has another name by now, and somebody else has this
name, it is the other one: so a film also works in a scene that was made in the same way.

## Fields

### object

[`Option<ObjectId>`](../ae-scene/objectid.md)

Its number in the scene.

### name

`String`

Its name.

## Functions

### find

```rust
fn find(&self, world: &mut World, from: Entity) -> Option<Entity>
```

The entity of the object, for a film that `from` plays.

**Parameters**

- `world`: `&mut World`
- `from`: `Entity`

**Returns** `Option<Entity>`

### new

```rust
fn new(object: ObjectId, name: impl Into<String>) -> Self
```

An object with a number and a name.

**Parameters**

- `object`: [`ObjectId`](../ae-scene/objectid.md)
- `name`: `impl Into<String>`

**Returns** `Self`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `Eq`, `Hash`, `PartialEq`, `Serialize`
