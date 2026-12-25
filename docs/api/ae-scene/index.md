---
title: "ae-scene"
description: "Scene files of Astra Engine: objects with parts, and how they become entities."
source: "crates/ae-scene"
generated: true
---

# ae-scene

In games it is `astra_engine::scene`.

Scene files: what the editor writes and games open.

## Owns

[`SceneFile`](scenefile.md), a list of objects with a place and [parts](part.md), the [`PartKinds`](partkinds.md) that say
what a part can be set to and which components it becomes, and [`show`](index.md#show), which keeps the
entities of a world in step with a file.

## Does not own

Changing files by hand or mouse, which is the editor's, and drawing. `ae-scene-client` gives
shapes their meshes. A server opens the same files without it.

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
| [`Added`](added.md) | On the entity that stands for a scene that was [added](index.md#add_scene): all that came with it. |
| [`Ahead`](ahead.md) | Something that a part needs and that takes long, such as the file of a model, for [`PartKind::read_ahead`](partkind.md#read_ahead). |
| [`Branch`](branch.md) | An object of [`SceneFile::tree`](scenefile.md#tree). |
| [`Change`](change.md) | Something that is set by itself, because of what somebody has changed. |
| [`Child`](child.md) | Moves along with another entity. |
| [`Draft`](draft.md) | An object that somebody edits, for [`PartKind::looked_after`](partkind.md#looked_after). |
| [`Filled`](filled.md) | A scene in which every link to a pattern has become the objects of that pattern. |
| [`Follow`](follow.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) and [`Update`](../ae-app/update.md) in which children move to where their parents have gone. |
| [`FromScene`](fromscene.md) | The object of the scene file that an entity is. |
| [`Inside`](inside.md) | What is directly inside of an entity, kept in step with every [`Child`](child.md). |
| [`Kept`](kept.md) | On an entity that stays when another scene is [opened](index.md#open), with everything inside of it. |
| [`Loose`](loose.md) | On a child that goes its own way and does not follow its parent, such as a crate that falls out of a cart. |
| [`Object`](object.md) | A thing in a scene. |
| [`ObjectId`](objectid.md) | Names an object within its file. |
| [`Objects`](objects.md) | The same as [`entity_of`](index.md#entity_of) for systems. |
| [`Offer`](offer.md) | Something that the editor offers to add, ready to use: an object with some parts. |
| [`Opened`](opened.md) | The path of the scene that a game has opened last, as far as it is known. |
| [`Order`](order.md) | Which place an entity has among all objects of its scene, from top to bottom as the editor lists them. |
| [`Part`](part.md) | Something that an object is or does, such as a shape or a light. |
| [`PartKind`](partkind.md) | A kind of part: what it is called, what it can be set to and what it becomes. |
| [`PartKinds`](partkinds.md) | All kinds of parts that a project has. |
| [`Patterns`](patterns.md) | The files of patterns that were read. |
| [`Place`](place.md) | Where an object is, relative to its parent. |
| [`Property`](property.md) | Something that a part can be set to. |
| [`Regrouped`](regrouped.md) | Who was put into something else or taken out, and when. |
| [`Resumed`](resumed.md) | On every entity of a scene that was there when the game was saved with which one goes on. |
| [`SceneFile`](scenefile.md) | A scene: objects, in the order in which people see them. |
| [`SceneFileGem`](scenefilegem.md) | Lets an application use scene files, and shows one when it starts. |
| [`Session`](session.md) | A game as it is at a moment: which objects of the scene are gone or different, and what was made since. |
| [`Settings`](settings.md) | What a part is set to. |
| [`Shown`](shown.md) | Which entities [`show`](index.md#show) has made, and from what. |
| [`Tagged`](tagged.md) | Which entities have which [`Tags`](tags.md). |
| [`Tags`](tags.md) | The words on an entity, such as `enemy` and `boss`. |

## Enums

| Name | What it is |
|---|---|
| [`Form`](form.md) | The form of an entity that has a [shape](index.md#shape). |
| [`Holds`](holds.md) | What a property holds, with its default. |
| [`SceneError`](sceneerror.md) | Why a scene cannot be used. |
| [`Value`](value.md) | What a part can be set to. |

## Traits

| Name | What it is |
|---|---|
| [`AddPart`](addpart.md) | Adds kinds of parts to an application. |
| [`KeepInGames`](keepingames.md) | Puts more into saved games than objects, such as land that was dug up. |

## Functions

### add_part

```rust
fn add_part(world: &mut World, entity: Entity, part: Part)
```

Gives an entity a part, or changes the one that it has.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `part`: [`Part`](part.md)

### add_scene

```rust
fn add_scene(world: &mut World, name: &str, file: &SceneFile, at: Position) -> Entity
```

Puts a whole scene into the world, beside what is there, with its middle at a place. What it
gives stands for all of it, and takes it away again when it is [despawned](index.md#despawn). Its
cameras and suns are left out, as the world has its own.

**Parameters**

- `world`: `&mut World`
- `name`: `&str`
- `file`: [`&SceneFile`](scenefile.md)
- `at`: [`Position`](../ae-world/position.md)

**Returns** `Entity`

### create

```rust
fn create(world: &mut World, name: &str, at: (Sector, Transform)) -> Entity
```

Puts a new object without any parts into the world. It goes with the scene that is
[shown](index.md#show), and parts can be [added](index.md#add_part) to it.

**Parameters**

- `world`: `&mut World`
- `name`: `&str`
- `at`: [`(Sector, Transform)`](../ae-world/sector.md)

**Returns** `Entity`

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

### follow

```rust
fn follow(
    children: Query<'_, '_, (Entity, &mut Child)>,
    places: Query<'_, '_, (&'static mut Sector, &'static mut Transform)>,
    smooth: Query<'_, '_, Has<Smooth>>,
    loose: Query<'_, '_, (), With<Loose>>,
    order: Local<'_, Vec<(u16, Entity)>>,
    commands: Commands<'_, '_>,
)
```

Brings children to where their parents are. This runs in [`Follow`](follow.md). What moves things after
that, near the end of a tick, adds it once more behind itself.

**Parameters**

- `children`: [`Query<'_, '_, (Entity, &mut Child)>`](child.md)
- `places`: [`Query<'_, '_, (&'static mut Sector, &'static mut Transform)>`](../ae-world/sector.md)
- `smooth`: [`Query<'_, '_, Has<Smooth>>`](../ae-look/smooth.md)
- `loose`: [`Query<'_, '_, (), With<Loose>>`](loose.md)
- `order`: `Local<'_, Vec<(u16, Entity)>>`
- `commands`: `Commands<'_, '_>`

### forget_kept

```rust
fn forget_kept(world: &mut World)
```

Everything that was [kept](index.md#keep) goes with its scene after this.

**Parameters**

- `world`: `&mut World`

### helpers

```rust
fn helpers() -> &'static TaskPool
```

Threads for what takes long. Not those of the ticks, which must not wait for it.

**Returns** `&'static TaskPool`

### keep

```rust
fn keep(world: &mut World, entity: Entity) -> bool
```

Lets an entity stay when another scene is [opened](index.md#open), with everything inside of it.
It is taken out of what it was inside of. False if something else with the same name is kept
already: then this one is too many, as when its first scene is opened again.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`

**Returns** `bool`

### linear

```rust
fn linear(color: [f32; 3]) -> [f32; 3]
```

A colour as people and files write it, to the linear light that the renderer takes.

**Parameters**

- `color`: `[f32; 3]`

**Returns** `[f32; 3]`

### load

```rust
fn load(world: &mut World, path: &str)
```

Begins to read a scene of the project, with the models and whatever else its parts need, while
everything goes on. [`loaded`](index.md#loaded) says how far it is, and [`take_loaded`](index.md#take_loaded) gives it. It needs a
[`SceneFileGem`](scenefilegem.md).

**Parameters**

- `world`: `&mut World`
- `path`: `&str`

### loaded

```rust
fn loaded(world: &World, path: &str) -> Option<f32>
```

How much of a scene was [read ahead](index.md#load), from 0 to 1. Nothing if nobody has asked for it,
or if it cannot be read, which the console explains.

**Parameters**

- `world`: `&World`
- `path`: `&str`

**Returns** `Option<f32>`

### open

```rust
fn open(world: &mut World, file: &SceneFile)
```

Takes everything of the scene that is shown out of the world, also copies that a game has
made, and shows another one, or the same one from its beginning. Entities that do not come
from a scene stay, and so do those that are [kept](index.md#keep).

**Parameters**

- `world`: `&mut World`
- `file`: [`&SceneFile`](scenefile.md)

### part

```rust
fn part<'w>(world: &'w World, entity: Entity, kind: &str) -> Option<&'w Part>
```

What a part of an entity is set to now. Nothing if it has no such part.

**Parameters**

- `world`: `&'w World`
- `entity`: `Entity`
- `kind`: `&str`

**Returns** [`Option<&'w Part>`](part.md)

### put_in

```rust
fn put_in(world: &mut World, entity: Entity, parent: Option<Entity>) -> bool
```

Puts an entity into another one, or into none. It stays where it is in the world, and from
then on moves along. False if that is not possible, as nothing can be inside of itself.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `parent`: `Option<Entity>`

**Returns** `bool`

### set

```rust
fn set(world: &mut World, entity: Entity, kind: &str, key: &str, value: Value) -> bool
```

Changes a setting of a part while a game runs, as if it had been set in the editor. The
scene itself stays as it is. False if the entity has no such part or setting.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `kind`: `&str`
- `key`: `&str`
- `value`: [`Value`](value.md)

**Returns** `bool`

### shape

```rust
fn shape(
    build: impl Fn(&mut World, Entity, &Settings<'_>, &Path) + Send + Sync + 'static,
    remove: impl Fn(&mut World, Entity) + Send + Sync + 'static,
) -> PartKind
```

The part [`SHAPE`](index.md#shape): it gives an entity its [`Form`](form.md), and then does what else is to be done. This
is for whoever draws.

**Parameters**

- `build`: [`impl Fn(&mut World, Entity, &Settings<'_>, &Path) + Send + Sync + 'static`](settings.md)
- `remove`: `impl Fn(&mut World, Entity) + Send + Sync + 'static`

**Returns** [`PartKind`](partkind.md)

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

### spawn_pattern

```rust
fn spawn_pattern(
    world: &mut World,
    path: &str,
    at: (Sector, Transform),
) -> Option<Entity>
```

Puts a new one of a [pattern](patterns.md) into the world. `path` is that of its file,
in the folder in which files of the shown scene are looked for.

Gives nothing if the file cannot be used, which the console explains.

**Parameters**

- `world`: `&mut World`
- `path`: `&str`
- `at`: [`(Sector, Transform)`](../ae-world/sector.md)

**Returns** `Option<Entity>`

### take_loaded

```rust
fn take_loaded(world: &mut World, path: &str) -> Option<Arc<SceneFile>>
```

A scene that was [read ahead](index.md#load), if all of it is there. It is forgotten here.

**Parameters**

- `world`: `&mut World`
- `path`: `&str`

**Returns** [`Option<Arc<SceneFile>>`](scenefile.md)

### take_part

```rust
fn take_part(world: &mut World, entity: Entity, kind: &str) -> Option<Part>
```

Takes a part away from an entity, and gives back what it was set to.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `kind`: `&str`

**Returns** [`Option<Part>`](part.md)

### with_inside

```rust
fn with_inside(world: &World, entity: Entity) -> Vec<Entity>
```

An entity with everything inside of it, parents first.

**Parameters**

- `world`: `&World`
- `entity`: `Entity`

**Returns** `Vec<Entity>`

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

### TAGS

```rust
const TAGS: &str = "tags";
```

The key of the part with words by which others find it.

## Type aliases

### Arrive

```rust
type Arrive = Box<dyn FnOnce(&mut World) + Send>;
```

Puts into the world what was read.

### More

```rust
type More = BTreeMap<String, Value>;
```

What scripts and gems know about an object, by their names.
