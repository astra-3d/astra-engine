---
title: "Desk"
description: "What a panel can ask the editor, and tell it."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/panel.rs"
generated: true
---

# Desk

```rust
use ae_editor::Desk;
```

What a panel can ask the editor, and tell it. Copies are the same desk.

Whatever says that something is followed is a signal of Astra: a widget that asks for it is
drawn again when it changes.

## Functions

| Name | What it does |
|---|---|
| [`hold`](#hold) | Gives the pointer something to do in the scene, or takes it away again. |
| [`is_on`](#is_on) | Whether this panel is a [`mode`](panel.md#mode) that is on. |
| [`hold_while_on`](#hold_while_on) | Gives the pointer something whenever the mode of this panel is on. |
| [`add`](#add) | Adds an object in the middle of the scene and selects it. |
| [`look_at`](#look_at) | Lets the eye of the scene look at a place, from so many metres away. |
| [`below`](#below) | What lies below a place: the object, the place on it, and where its surface looks. |
| [`holds`](#holds) | Whether the pointer has what this panel gave it. |
| [`in_scene`](#in_scene) | Asks or changes something in the scene as the editor shows it, with the entity of an object. |
| [`set`](#set) | Changes a setting of an object in the scene, which gets the part if it has none. |
| [`folder`](#folder) | The folder of the project. |
| [`file`](#file) | The file that is open in the panel, by its path in the project. |
| [`open`](#open) | Opens another file in the panel, or none, and brings the panel to the front. |
| [`open_code`](#open_code) | Opens a file of the project in the program that the user writes code with. |
| [`files`](#files) | The files of the project with one of these endings. |
| [`write`](#write) | Writes a file of the project. |
| [`write_bytes`](#write_bytes) | The same for a file that is not a text. |
| [`tell`](#tell) | Says something in the bar at the bottom, until something else happens. |
| [`complain`](#complain) | Writes a mistake into the console. |
| [`selected`](#selected) | The object that is selected in the scene, the last one of several. |
| [`scene`](#scene) | The scene that is edited. |
| [`setting`](#setting) | The setting of a part of an object, also if it comes from a file of an object. |
| [`find`](#find) | The first object of the scene for which something is so, with its parts. |
| [`is_playing`](#is_playing) | Whether a game runs or waits. |
| [`frames`](#frames) | Goes up with each frame of the game. |
| [`playing`](#playing) | Asks or changes something in the game that runs, with the entity that an object of the scene has become. |
| [`edited`](#edited) | Asks something in the world of the scene that is edited, such as what the gems and scripts of the project have added to it. |
| [`game`](#game) | The same for everything in the game that runs. |

### hold

```rust
fn hold(self, held: Option<Rc<dyn Held>>)
```

Gives the pointer something to do in the scene, or takes it away again. Another panel, a
handle of the editor or the escape key take it away too.

**Parameters**

- `held`: `Option<Rc<dyn Held>>`

### is_on

```rust
fn is_on(self) -> bool
```

Whether this panel is a [`mode`](panel.md#mode) that is on. It is followed.

**Returns** `bool`

### hold_while_on

```rust
fn hold_while_on(self, held: Rc<dyn Held>)
```

Gives the pointer something whenever the mode of this panel is on.

**Parameters**

- `held`: `Rc<dyn Held>`

### add

```rust
fn add(self, name: &str, parts: Vec<Part>) -> Option<ObjectId>
```

Adds an object in the middle of the scene and selects it. That is a step to undo.

**Parameters**

- `name`: `&str`
- `parts`: [`Vec<Part>`](../ae-scene/part.md)

**Returns** [`Option<ObjectId>`](../ae-scene/objectid.md)

### look_at

```rust
fn look_at(self, place: Vec3, distance: f32)
```

Lets the eye of the scene look at a place, from so many metres away.

**Parameters**

- `place`: `Vec3`
- `distance`: `f32`

### below

```rust
fn below(self, from: Vec3, land: Option<ObjectId>) -> Option<(ObjectId, Vec3, Vec3)>
```

What lies below a place: the object, the place on it, and where its surface looks. Things
that are not objects of the scene, such as plants, are gone through. Of `land`, only the
place is looked for, and it says that it looks up.

**Parameters**

- `from`: `Vec3`
- `land`: [`Option<ObjectId>`](../ae-scene/objectid.md)

**Returns** [`Option<(ObjectId, Vec3, Vec3)>`](../ae-scene/objectid.md)

### holds

```rust
fn holds(self) -> bool
```

Whether the pointer has what this panel gave it. It is followed.

**Returns** `bool`

### in_scene

```rust
fn in_scene<R>(
    self,
    object: ObjectId,
    ask: impl FnOnce(&mut World, Entity) -> R,
) -> Option<R>
```

Asks or changes something in the scene as the editor shows it, with the entity of an
object. It is shown at once, but nothing of it is saved. No signal may be set inside.

**Parameters**

- `object`: [`ObjectId`](../ae-scene/objectid.md)
- `ask`: `impl FnOnce(&mut World, Entity) -> R`

**Returns** `Option<R>`

### set

```rust
fn set(self, object: ObjectId, part: &str, key: &str, value: Value)
```

Changes a setting of an object in the scene, which gets the part if it has none. That is
a step to undo.

**Parameters**

- `object`: [`ObjectId`](../ae-scene/objectid.md)
- `part`: `&str`
- `key`: `&str`
- `value`: [`Value`](../ae-scene/value.md)

### folder

```rust
fn folder(self) -> PathBuf
```

The folder of the project.

**Returns** `PathBuf`

### file

```rust
fn file(self) -> Option<String>
```

The file that is open in the panel, by its path in the project. It is followed, and the
same one is still open when the editor starts again.

**Returns** `Option<String>`

### open

```rust
fn open(self, path: Option<&str>)
```

Opens another file in the panel, or none, and brings the panel to the front.

**Parameters**

- `path`: `Option<&str>`

### open_code

```rust
fn open_code(self, path: &str)
```

Opens a file of the project in the program that the user writes code with.

**Parameters**

- `path`: `&str`

### files

```rust
fn files(self, endings: &[&str]) -> Vec<String>
```

The files of the project with one of these endings. They are followed.

**Parameters**

- `endings`: `&[&str]`

**Returns** `Vec<String>`

### write

```rust
fn write(self, path: &str, text: &str) -> Result<(), String>
```

Writes a file of the project. A crash in the middle leaves the old one as it was.

#### Errors

Says why it could not be written, or that the path leads out of the project.

**Parameters**

- `path`: `&str`
- `text`: `&str`

**Returns** `Result<(), String>`

### write_bytes

```rust
fn write_bytes(self, path: &str, bytes: &[u8]) -> Result<(), String>
```

The same for a file that is not a text.

#### Errors

Says why it could not be written, or that the path leads out of the project.

**Parameters**

- `path`: `&str`
- `bytes`: `&[u8]`

**Returns** `Result<(), String>`

### tell

```rust
fn tell(self, text: impl Into<String>)
```

Says something in the bar at the bottom, until something else happens.

**Parameters**

- `text`: `impl Into<String>`

### complain

```rust
fn complain(self, text: impl Into<String>)
```

Writes a mistake into the console.

**Parameters**

- `text`: `impl Into<String>`

### selected

```rust
fn selected(self) -> Option<ObjectId>
```

The object that is selected in the scene, the last one of several. It is followed.

**Returns** [`Option<ObjectId>`](../ae-scene/objectid.md)

### scene

```rust
fn scene(self) -> Rc<SceneFile>
```

The scene that is edited. It is followed.

**Returns** [`Rc<SceneFile>`](../ae-scene/scenefile.md)

### setting

```rust
fn setting(self, object: ObjectId, part: &str, key: &str) -> Option<Value>
```

The setting of a part of an object, also if it comes from a file of an object. None if
the object has no such part, or the setting is as in the beginning. It is followed.

**Parameters**

- `object`: [`ObjectId`](../ae-scene/objectid.md)
- `part`: `&str`
- `key`: `&str`

**Returns** [`Option<Value>`](../ae-scene/value.md)

### find

```rust
fn find(self, is: impl FnMut(Self, ObjectId) -> bool) -> Option<ObjectId>
```

The first object of the scene for which something is so, with its parts. It is followed.

**Parameters**

- `is`: [`impl FnMut(Self, ObjectId) -> bool`](../ae-scene/objectid.md)

**Returns** [`Option<ObjectId>`](../ae-scene/objectid.md)

### is_playing

```rust
fn is_playing(self) -> bool
```

Whether a game runs or waits. It is followed.

**Returns** `bool`

### frames

```rust
fn frames(self) -> u32
```

Goes up with each frame of the game. It is followed.

**Returns** `u32`

### playing

```rust
fn playing<R>(
    self,
    object: ObjectId,
    ask: impl FnOnce(&mut World, Entity) -> R,
) -> Option<R>
```

Asks or changes something in the game that runs, with the entity that an object of the
scene has become. None if there is no game, or no such object in it. No signal may be set
inside.

**Parameters**

- `object`: [`ObjectId`](../ae-scene/objectid.md)
- `ask`: `impl FnOnce(&mut World, Entity) -> R`

**Returns** `Option<R>`

### edited

```rust
fn edited<R>(self, ask: impl FnOnce(&mut World) -> R) -> R
```

Asks something in the world of the scene that is edited, such as what the gems and scripts
of the project have added to it. It is there without a game too. No signal may be set
inside.

**Parameters**

- `ask`: `impl FnOnce(&mut World) -> R`

**Returns** `R`

### game

```rust
fn game<R>(self, ask: impl FnOnce(&mut World) -> R) -> Option<R>
```

The same for everything in the game that runs.

**Parameters**

- `ask`: `impl FnOnce(&mut World) -> R`

**Returns** `Option<R>`

## Traits

`Clone`, `Copy`
