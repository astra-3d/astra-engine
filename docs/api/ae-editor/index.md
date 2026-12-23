---
title: "ae-editor"
description: "The Astra Engine editor, as a library that projects build with their own gems."
source: "crates/ae-editor"
generated: true
---

# ae-editor

The editor of Astra Engine, as a library that each project builds with its own gems.

## Owns

The editor's window: the scene and the game, the objects and their parts, the files of the
project and the console. It is built with the Astra GUI framework.

## Does not own

Widgets, which are Astra's. If something is hard to express with its public API, fix it in
Astra. Scene files and what becomes of them, which are
`ae-scene`'s.

## Use

```rust
use astra_engine_client::prelude::*;
use ae_editor::Project;

// Everything of the game but its window, which the editor has.
fn game() -> App {
    App::new()
}

ae_editor::run(Project::new(".", game), None, Default::default())?;
```

## How it works

The scene that is edited is a [`SceneFile`](../ae-scene/scenefile.md). One [`App`](../ae-app/app.md) shows it, and runs nothing but
drawing. Another one is made when somebody presses play, runs the whole game, and is thrown
away afterwards, so a game can never damage a scene.

## Structs

| Name | What it is |
|---|---|
| [`Project`](project.md) | A game that is edited. |
| [`Shown`](shown.md) | What a [`screenshot`](index.md#screenshot) shows. |
| [`Source`](source.md) | How the program with the editor was built, so that it can be built again. |

## Macros

### source

How the program that this is written in was built. For
[`Project::scripts`](project.md#scripts).

## Functions

### fonts

```rust
fn fonts() -> FontSystem
```

The fonts of the window.

**Returns** `FontSystem`

### run

```rust
fn run(
    project: Project,
    scene: Option<&Path>,
    options: AppOptions,
) -> Result<RunReport, Box<dyn Error>>
```

Opens the editor and runs until its window is closed. It begins with a scene, with what was
not saved the last time, or with a new one.

`options` controls the run itself, such as its length in a smoke test. Its window and looks
are the editor's own. Must be called from the main thread.

#### Errors

Fails if the scene cannot be read, the window or the GPU cannot be set up, or the GPU fails
while running.

**Parameters**

- `project`: [`Project`](project.md)
- `scene`: `Option<&Path>`
- `options`: `AppOptions`

**Returns** `Result<RunReport, Box<dyn Error>>`

### screenshot

```rust
fn screenshot(
    project: &Project,
    shown: &Shown,
    path: &Path,
    [width, height]: [u32; 2],
) -> Result<(), Box<dyn Error>>
```

Draws the editor into a PNG file, without a window.

#### Errors

Fails if the scene cannot be read, something is asked for that is not there, there is no
GPU that can do it, or the file cannot be written.

**Parameters**

- `project`: [`&Project`](project.md)
- `shown`: [`&Shown`](shown.md)
- `path`: `&Path`
- `[width, height]`: `[u32; 2]`

**Returns** `Result<(), Box<dyn Error>>`

### theme

```rust
fn theme() -> Theme
```

The theme of the window. Outlines have the colour of the canvas, and fields are flat and
dark.

**Returns** `Theme`
