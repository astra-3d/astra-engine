---
title: "Controls"
description: "The controls of the game, and those that the player has chosen instead."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/controls.rs"
generated: true
---

# Controls

```rust
use astra_engine_client::script::Controls;
```

The controls of the game, and those that the player has chosen instead.

They are in `controls.json` in the folder of the project. Without that file there are
`Ahead`, `Back`, `Left`, `Right`, `Jump`, `Run`, `Fire`, `Use` and `Menu`.

## Constants

### FILE

```rust
const FILE: &'static str = "controls.json";
```

The name of the file.

## Functions

| Name | What it does |
|---|---|
| [`usual`](#usual) | Those of a project that has none of its own. |
| [`read`](#read) | Reads those of a project. |
| [`write`](#write) | Writes those of a project. |
| [`forget`](#forget) | Reads the file again before the next frame. |
| [`all`](#all) | All controls as they are now, in their order. |

### usual

```rust
fn usual() -> Vec<Control>
```

Those of a project that has none of its own.

**Returns** [`Vec<Control>`](control.md)

### read

```rust
fn read(folder: &Path) -> Result<Vec<Control>>
```

Reads those of a project.

#### Errors

If there is a file that cannot be used.

**Parameters**

- `folder`: `&Path`

**Returns** [`Result<Vec<Control>>`](control.md)

### write

```rust
fn write(folder: &Path, controls: &[Control]) -> Result<()>
```

Writes those of a project. A crash in the middle leaves the old file as it was.

#### Errors

If the file cannot be written.

**Parameters**

- `folder`: `&Path`
- `controls`: [`&[Control]`](control.md)

**Returns** `Result<()>`

### forget

```rust
fn forget(&mut self)
```

Reads the file again before the next frame.

### all

```rust
fn all(&self) -> &[Control]
```

All controls as they are now, in their order.

**Returns** [`&[Control]`](control.md)

## Traits

`Component`, `Debug`, `Default`, `Resource`
