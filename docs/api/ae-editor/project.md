---
title: "Project"
description: "A game that is edited."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/lib.rs"
generated: true
---

# Project

```rust
use ae_editor::Project;
```

A game that is edited.

## Functions

### new

```rust
fn new(
    folder: impl Into<PathBuf>,
    app: impl Fn() -> App + Send + Sync + 'static,
) -> Self
```

A project in a folder. `app` makes the game with all of its gems, but without
[`ClientGem`](../astra-engine-client/clientgem.md), as the editor has the window. It is called
again every time that the game is played.

**Parameters**

- `folder`: `impl Into<PathBuf>`
- `app`: [`impl Fn() -> App + Send + Sync + 'static`](../ae-app/app.md)

**Returns** `Self`

### scripts

```rust
fn scripts(self, source: Source) -> Self
```

Lets people write scripts for the game while it is
edited. They are in the folder `scripts` of the project, whose `mod.rs` the editor
writes. The program has that file as a module and calls its `add`:

```rust
#[path = "../scripts/mod.rs"]
mod scripts;

fn game() -> App {
    let mut app = App::new();
    scripts::add(&mut app);
    app
}

Project::new(".", game).scripts(ae_editor::source!())
```

When code changes, the editor builds the program again and lets it take over the
window. For that, [`run`](index.md#run) starts the program a second time, and `main` should do
nothing before it that must happen only once.

**Parameters**

- `source`: [`Source`](source.md)

**Returns** `Self`

### panel

```rust
fn panel(self, panel: Panel) -> Self
```

Adds a panel to the window, such as the one that a gem has for its own files. It is in
the menu "Window", and in front once one of its files is opened.

**Parameters**

- `panel`: [`Panel`](panel.md)

**Returns** `Self`

## Traits

`Clone`
