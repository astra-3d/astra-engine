---
title: "Preview"
description: "A small game of its own in a panel, such as a character that shows a movement."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/panel.rs"
generated: true
---

# Preview

```rust
use ae_editor::Preview;
```

A small game of its own in a panel, such as a character that shows a movement. It is made
with the gems of the project, once somebody sees it, and runs while it is seen. Copies show
the same.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Shows a scene in a panel. |
| [`show`](#show) | Begins again with another scene. |
| [`update`](#update) | Goes on with another version of its scene: only what is different changes. |
| [`world`](#world) | Asks or changes something in its world. |
| [`trouble`](#trouble) | Why it cannot be shown. |
| [`round`](#round) | Goes up whenever it has gone on. |
| [`redraw`](#redraw) | Draws it again, after something was changed in its world. |
| [`runs`](#runs) | Whether time goes on in it. |
| [`run`](#run) | Lets time go on, or stand still. |
| [`advance`](#advance) | Lets it go on by some time, also if it stands still. |
| [`is_through`](#is_through) | Whether it is seen by the camera of its own world, and not by the eye. |
| [`look_through`](#look_through) | Sees it by the camera of its own world, or by the eye that the pointer moves. |
| [`walk`](#walk) | Lets one walk around in a whole scene: the right button looks around, the middle one or Shift moves along, and the wheel goes on. |
| [`eye`](#eye) | Where the eye is. |
| [`set_eye`](#set_eye) | Puts the eye somewhere. |
| [`look_at`](#look_at) | Moves what is looked at to a place, and leaves the angle and the distance. |
| [`lens`](#lens) | How it is seen in a part of the window, for what is drawn over it. |
| [`frame`](#frame) | Looks at a whole box from ahead, a little from the side. |
| [`element`](#element) | The picture. |
| [`desk`](#desk) | The desk that it was made with. |

### new

```rust
fn new(
    desk: Desk,
    scene: SceneFile,
    prepare: impl Fn(&mut App) + Send + Sync + 'static,
) -> Self
```

Shows a scene in a panel. `prepare` can add systems and gems to its app, after those of
the project.

**Parameters**

- `desk`: [`Desk`](desk.md)
- `scene`: [`SceneFile`](../ae-scene/scenefile.md)
- `prepare`: [`impl Fn(&mut App) + Send + Sync + 'static`](../ae-app/app.md)

**Returns** `Self`

### show

```rust
fn show(&self, scene: SceneFile)
```

Begins again with another scene.

**Parameters**

- `scene`: [`SceneFile`](../ae-scene/scenefile.md)

### update

```rust
fn update(&self, scene: SceneFile)
```

Goes on with another version of its scene: only what is different changes.

**Parameters**

- `scene`: [`SceneFile`](../ae-scene/scenefile.md)

### world

```rust
fn world<R>(&self, ask: impl FnOnce(&mut World) -> R) -> Option<R>
```

Asks or changes something in its world. None as long as nobody has seen it, or if it
cannot be shown. No signal may be set inside.

**Parameters**

- `ask`: `impl FnOnce(&mut World) -> R`

**Returns** `Option<R>`

### trouble

```rust
fn trouble(&self) -> Option<String>
```

Why it cannot be shown.

**Returns** `Option<String>`

### round

```rust
fn round(&self) -> u32
```

Goes up whenever it has gone on. It is followed.

**Returns** `u32`

### redraw

```rust
fn redraw(&self)
```

Draws it again, after something was changed in its world.

### runs

```rust
fn runs(&self) -> bool
```

Whether time goes on in it. It is followed.

**Returns** `bool`

### run

```rust
fn run(&self, runs: bool)
```

Lets time go on, or stand still.

**Parameters**

- `runs`: `bool`

### advance

```rust
fn advance(&self, elapsed: Duration)
```

Lets it go on by some time, also if it stands still.

**Parameters**

- `elapsed`: `Duration`

### is_through

```rust
fn is_through(&self) -> bool
```

Whether it is seen by the camera of its own world, and not by the eye. It is followed.

**Returns** `bool`

### look_through

```rust
fn look_through(&self, through: bool)
```

Sees it by the camera of its own world, or by the eye that the pointer moves.

**Parameters**

- `through`: `bool`

### walk

```rust
fn walk(&self)
```

Lets one walk around in a whole scene: the right button looks around, the middle one or
Shift moves along, and the wheel goes on.

### eye

```rust
fn eye(&self) -> Eye
```

Where the eye is. It is followed.

**Returns** [`Eye`](eye.md)

### set_eye

```rust
fn set_eye(&self, eye: Eye)
```

Puts the eye somewhere.

**Parameters**

- `eye`: [`Eye`](eye.md)

### look_at

```rust
fn look_at(&self, place: Vec3)
```

Moves what is looked at to a place, and leaves the angle and the distance.

**Parameters**

- `place`: `Vec3`

### lens

```rust
fn lens(&self, area: Rect) -> Lens
```

How it is seen in a part of the window, for what is drawn over it. It is followed.

**Parameters**

- `area`: `Rect`

**Returns** [`Lens`](lens.md)

### frame

```rust
fn frame(&self, corners: [Vec3; 2])
```

Looks at a whole box from ahead, a little from the side.

**Parameters**

- `corners`: `[Vec3; 2]`

### element

```rust
fn element(&self, name: &str, each: impl Fn(&Self) + 'static) -> Element
```

The picture. One can go around it with the pointer and nearer with the wheel. `each` is
called after each step in time.

**Parameters**

- `name`: `&str`
- `each`: `impl Fn(&Self) + 'static`

**Returns** `Element`

### desk

```rust
fn desk(&self) -> Desk
```

The desk that it was made with.

**Returns** [`Desk`](desk.md)

## Traits

`Clone`
