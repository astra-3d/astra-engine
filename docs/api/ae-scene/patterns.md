---
title: "Patterns"
description: "The files of patterns that were read."
kind: "resource"
package: "ae-scene"
source: "crates/ae-scene/src/pattern.rs"
generated: true
---

# Patterns

```rust
use astra_engine_client::scene::Patterns;
```

The files of patterns that were read. They stay in memory, so that making thousands of
things from one reads it once.

## Constants

### EXTENSION

```rust
const EXTENSION: &'static str = "aobject";
```

The ending of files with a pattern.

## Functions

### forget

```rust
fn forget(&mut self)
```

Reads all files again when they are needed next, as they may have changed.

### get

```rust
fn get(&mut self, folder: &Path, path: &str) -> Option<Arc<SceneFile>>
```

A pattern, with those that are inside of it filled in. It has one object that is not
inside of another one. Nothing if the file cannot be used, which the console explains.

**Parameters**

- `folder`: `&Path`
- `path`: `&str`

**Returns** [`Option<Arc<SceneFile>>`](scenefile.md)

### fill

```rust
fn fill(&mut self, file: &SceneFile, folder: &Path) -> Filled
```

Replaces links by what they lead to. Numbers of new objects depend only on the link and
the pattern, so they are the same every time.

**Parameters**

- `file`: [`&SceneFile`](scenefile.md)
- `folder`: `&Path`

**Returns** [`Filled`](filled.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
