---
title: "PartKind"
description: "A kind of part: what it is called, what it can be set to and what it becomes."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# PartKind

```rust
use astra_engine::scene::PartKind;
```

A kind of part: what it is called, what it can be set to and what it becomes.

## Fields

### key

`&'static str`

Its name in files. Changing it breaks them.

### name

`&'static str`

Its name for people.

### about

`&'static str`

What it does, in a sentence.

### properties

[`&'static [Property]`](property.md)

What it can be set to.

### source

`Option<&'static str>`

The file in which it is written, if it is a script.

### goes_with

`&'static [&'static str]`

Objects that get a part with one of these keys get this one too.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A part that becomes one component, or a bundle of them. |
| [`with`](#with) | A part that does more than adding a component. |
| [`written_in`](#written_in) | Says that it is a script, and in which file it is written. |
| [`looked_after`](#looked_after) | Runs when somebody changes its settings in the editor, and may change more of the object. |
| [`read_ahead`](#read_ahead) | Says what has to be read before it can be built, such as a file, so that scenes can be [read ahead](index.md#load) in another thread. |
| [`along_with`](#along_with) | Lets the editor add it together with any of these other parts. |
| [`outlined`](#outlined) | Shows in the editor what cannot be seen: lines from point to point around a selected object. |
| [`outline`](#outline) | The lines around an entity with this part. |
| [`property`](#property) | The property with a key. |
| [`read`](#read) | What a part of this kind is set to. |

### new

```rust
fn new<B: Bundle>(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    properties: &'static [Property],
    make: impl Fn(&Settings<'_>) -> B + Send + Sync + 'static,
) -> Self
```

A part that becomes one component, or a bundle of them.

```rust
use ae_ecs::prelude::*;
use ae_scene::{PartKind, Property};

#[derive(Component)]
struct Spin(f32);

const SPIN: &[Property] =
    &[Property::number("speed", "Speed", "Turns in a second.", 0.5, (-10.0, 10.0), "/s")];

let kind = PartKind::new("spin", "Spin", "Turns around the upright axis.", SPIN, |set| {
    Spin(set.number("speed"))
});
assert_eq!(kind.key, "spin");
```

**Parameters**

- `key`: `&'static str`
- `name`: `&'static str`
- `about`: `&'static str`
- `properties`: [`&'static [Property]`](property.md)
- `make`: [`impl Fn(&Settings<'_>) -> B + Send + Sync + 'static`](settings.md)

**Returns** `Self`

### with

```rust
fn with(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    properties: &'static [Property],
    build: impl Fn(&mut World, Entity, &Settings<'_>, &Path) + Send + Sync + 'static,
    remove: impl Fn(&mut World, Entity) + Send + Sync + 'static,
) -> Self
```

A part that does more than adding a component. `build` also gets the folder of the
project, and `remove` undoes what it did.

**Parameters**

- `key`: `&'static str`
- `name`: `&'static str`
- `about`: `&'static str`
- `properties`: [`&'static [Property]`](property.md)
- `build`: [`impl Fn(&mut World, Entity, &Settings<'_>, &Path) + Send + Sync + 'static`](settings.md)
- `remove`: `impl Fn(&mut World, Entity) + Send + Sync + 'static`

**Returns** `Self`

### written_in

```rust
fn written_in(self, file: &'static str) -> Self
```

Says that it is a script, and in which file it is written.

**Parameters**

- `file`: `&'static str`

**Returns** `Self`

### looked_after

```rust
fn looked_after(self, edit: impl Fn(&mut Draft) + Send + Sync + 'static) -> Self
```

Runs when somebody changes its settings in the editor, and may change more of the object.

**Parameters**

- `edit`: [`impl Fn(&mut Draft) + Send + Sync + 'static`](draft.md)

**Returns** `Self`

### read_ahead

```rust
fn read_ahead(
    self,
    needs: impl Fn(&World, &Settings<'_>, &Path) -> Option<Ahead> + Send + Sync + 'static,
) -> Self
```

Says what has to be read before it can be built, such as a file, so that scenes can be
[read ahead](index.md#load) in another thread. Nothing if it is there already.

**Parameters**

- `needs`: [`impl Fn(&World, &Settings<'_>, &Path) -> Option<Ahead> + Send + Sync + 'static`](settings.md)

**Returns** `Self`

### along_with

```rust
fn along_with(self, keys: &'static [&'static str]) -> Self
```

Lets the editor add it together with any of these other parts. A new shape has a
collider in this way, and people can take it off again.

**Parameters**

- `keys`: `&'static [&'static str]`

**Returns** `Self`

### outlined

```rust
fn outlined(
    self,
    lines: impl Fn(&World, Entity) -> Vec<Vec<Vec3>> + Send + Sync + 'static,
) -> Self
```

Shows in the editor what cannot be seen: lines from point to point around a selected
object. They are in metres from its place and turn with it, but its scale does not
change them.

**Parameters**

- `lines`: `impl Fn(&World, Entity) -> Vec<Vec<Vec3>> + Send + Sync + 'static`

**Returns** `Self`

### outline

```rust
fn outline(&self, world: &World, entity: Entity) -> Vec<Vec<Vec3>>
```

The lines around an entity with this part.

**Parameters**

- `world`: `&World`
- `entity`: `Entity`

**Returns** `Vec<Vec<Vec3>>`

### property

```rust
fn property(&self, key: &str) -> Option<&'static Property>
```

The property with a key.

**Parameters**

- `key`: `&str`

**Returns** [`Option<&'static Property>`](property.md)

### read

```rust
fn read<'a>(&self, part: &'a Part) -> Settings<'a>
```

What a part of this kind is set to.

**Parameters**

- `part`: [`&'a Part`](part.md)

**Returns** [`Settings<'a>`](settings.md)

## Traits

`Clone`, `Debug`
