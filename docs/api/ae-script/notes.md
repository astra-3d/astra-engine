---
title: "Notes"
description: "What objects say about themselves with Me::note."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/note.rs"
generated: true
---

# Notes

```rust
use astra_engine::script::Notes;
```

What objects say about themselves with [`Me::note`](me.md#note). It is only there if somebody watches, as
the editor does. Otherwise notes cost next to nothing, and their text is not even made.

## Functions

| Name | What it does |
|---|---|
| [`watch`](#watch) | Listens to these objects from now on, and forgets what others have said. |
| [`watched`](#watched) | The objects to which somebody listens. |
| [`is_watched`](#is_watched) | Whether anybody listens to an object. |
| [`of`](#of) | What an object has said last under each name, in the order in which the names came. |

### watch

```rust
fn watch(&mut self, who: Vec<Entity>)
```

Listens to these objects from now on, and forgets what others have said.

**Parameters**

- `who`: `Vec<Entity>`

### watched

```rust
fn watched(&self) -> &[Entity]
```

The objects to which somebody listens. Gems look here for whom to describe.

**Returns** `&[Entity]`

### is_watched

```rust
fn is_watched(&self, who: Entity) -> bool
```

Whether anybody listens to an object.

**Parameters**

- `who`: `Entity`

**Returns** `bool`

### of

```rust
fn of(&self, who: Entity) -> Vec<(String, String)>
```

What an object has said last under each name, in the order in which the names came.

**Parameters**

- `who`: `Entity`

**Returns** `Vec<(String, String)>`

## Traits

`Component`, `Debug`, `Default`, `Resource`
