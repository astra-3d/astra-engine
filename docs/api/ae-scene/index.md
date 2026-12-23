---
title: "ae-scene"
description: "Scene files of Astra Engine: objects with parts, and how they become entities."
source: "crates/ae-scene"
generated: true
---

# ae-scene

In games it is `astra_engine_client::scene`.

Scene files: what the editor writes and games open.

## Owns

[`SceneFile`](scenefile.md), a list of objects with a place and [parts](part.md), the [`PartKinds`](partkinds.md) that say
what a part can be set to and which components it becomes, and [`show`](index.md#show), which keeps the
entities of a world in step with a file.

## Does not own

Changing files by hand or mouse, which is the editor's, and the components themselves.

## In a game

```rust
use ae_app::App;
use ae_scene::SceneFileGem;

App::new().add_gem(SceneFileGem::open("scenes/town.ascene"));
```

A project adds [kinds of parts](partkind.md) of its own with [`AddPart::add_part`](addpart.md#add_part), and the
editor then offers them like those that come with the engine.

## Limits

While a game runs, children go where their parents go, in the [`Follow`](follow.md) part of each tick
and frame. A shear, as from turning inside of a stretched parent, is left out.

## Structs

| Name | What it is |
|---|---|
| [`Branch`](branch.md) | An object of [`SceneFile::tree`](scenefile.md#tree). |
| [`Child`](child.md) | Moves along with another entity. |
| [`Follow`](follow.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) and [`Update`](../ae-app/update.md) in which children move to where their parents have gone. |
| [`FromScene`](fromscene.md) | The object of the scene file that an entity is. |
| [`Loose`](loose.md) | On a child that goes its own way and does not follow its parent, such as a crate that falls out of a cart. |
| [`Meshes`](meshes.md) | The meshes that the shapes of a scene use. |
| [`Object`](object.md) | A thing in a scene. |
| [`ObjectId`](objectid.md) | Names an object within its file. |
| [`Objects`](objects.md) | The same as [`entity_of`](index.md#entity_of) for systems. |
| [`Part`](part.md) | Something that an object is or does, such as a shape or a light. |
| [`PartKind`](partkind.md) | A kind of part: what it is called, what it can be set to and what it becomes. |
| [`PartKinds`](partkinds.md) | All kinds of parts that a project has. |
| [`Place`](place.md) | Where an object is, relative to its parent. |
| [`Property`](property.md) | Something that a part can be set to. |
| [`SceneFile`](scenefile.md) | A scene: objects, in the order in which people see them. |
| [`SceneFileGem`](scenefilegem.md) | Lets an application use scene files, and shows one when it starts. |
| [`Settings`](settings.md) | What a part is set to. |
| [`Shown`](shown.md) | Which entities [`show`](index.md#show) has made, and from what. |

## Enums

| Name | What it is |
|---|---|
| [`Holds`](holds.md) | What a property holds, with its default. |
| [`SceneError`](sceneerror.md) | Why a scene cannot be used. |
| [`Value`](value.md) | What a part can be set to. |

## Traits

| Name | What it is |
|---|---|
| [`AddPart`](addpart.md) | Adds kinds of parts to an application. |

## Functions

### despawn

```rust
fn despawn(world: &mut World, entity: Entity)
```

Takes an entity of a scene and everything inside of it out of the world, and undoes what
their parts have done. Other entities are only despawned.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`

### entity_of

```rust
fn entity_of(world: &World, from: Entity, id: ObjectId) -> Option<Entity>
```

Which entity an object is, for something `from` the same scene. Things that were
[spawned](index.md#spawn) together find each other, and not the ones that they were made from.

**Parameters**

- `world`: `&World`
- `from`: `Entity`
- `id`: [`ObjectId`](objectid.md)

**Returns** `Option<Entity>`

### linear

```rust
fn linear(color: [f32; 3]) -> [f32; 3]
```

A colour as people and files write it, to the linear light that the renderer takes.

**Parameters**

- `color`: `[f32; 3]`

**Returns** `[f32; 3]`

### show

```rust
fn show(world: &mut World, file: &SceneFile, folder: &Path)
```

Brings the entities of a world in step with a scene: it adds, changes and removes only what
is different from the last time. `folder` is where the paths of files begin.

**Parameters**

- `world`: `&mut World`
- `file`: [`&SceneFile`](scenefile.md)
- `folder`: `&Path`

### spawn

```rust
fn spawn(
    world: &mut World,
    object: ObjectId,
    at: Option<(Sector, Transform)>,
) -> Option<Entity>
```

Puts another one of an object of the scene into the world, with everything inside of it.
The object may be turned off, so that it is only a pattern for others. Without a place it
is where the object is in the scene.

Gives nothing if the scene that is [shown](index.md#show) has no such object.

**Parameters**

- `world`: `&mut World`
- `object`: [`ObjectId`](objectid.md)
- `at`: [`Option<(Sector, Transform)>`](../ae-world/sector.md)

**Returns** `Option<Entity>`

## Constants

### CAMERA

```rust
const CAMERA: &str = "camera";
```

The key of the part that takes the picture.

### LIGHT

```rust
const LIGHT: &str = "light";
```

The key of the part that shines from its place.

### SHAPE

```rust
const SHAPE: &str = "shape";
```

The key of the part that has a shape.

### SUN

```rust
const SUN: &str = "sun";
```

The key of the part that is the sun.
