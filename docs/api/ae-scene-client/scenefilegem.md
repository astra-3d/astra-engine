---
title: "SceneFileGem"
description: "Lets an application use scene files, shows one when it starts, and draws its shapes."
kind: "gem"
package: "ae-scene-client"
source: "crates/ae-scene-client/src/lib.rs"
generated: true
---

# SceneFileGem

```rust
use astra_engine_client::scene::SceneFileGem;
```

Lets an application use scene files, shows one when it starts, and draws its shapes. It takes the
place of the one in `ae_scene`, which is for servers.

```rust
use ae_app::App;
use ae_scene_client::SceneFileGem;

App::new().add_gem(SceneFileGem::open("scenes/town.ascene"));
```

## Functions

### open

```rust
fn open(path: impl Into<PathBuf>) -> Self
```

Shows a scene when the application starts. Files that it names are looked for in the
folder in which the application runs.

**Parameters**

- `path`: `impl Into<PathBuf>`

**Returns** `Self`

### in_folder

```rust
fn in_folder(self, folder: impl Into<PathBuf>) -> Self
```

Looks for files in a folder.

**Parameters**

- `folder`: `impl Into<PathBuf>`

**Returns** `Self`

## Traits

`Clone`, `Debug`, `Default`, `Gem`
