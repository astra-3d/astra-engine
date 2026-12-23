---
title: "SceneFileGem"
description: "Lets an application use scene files, and shows one when it starts."
kind: "gem"
package: "ae-scene"
source: "crates/ae-scene/src/shown.rs"
generated: true
---

# SceneFileGem

```rust
use astra_engine_client::scene::SceneFileGem;
```

Lets an application use scene files, and shows one when it starts.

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
