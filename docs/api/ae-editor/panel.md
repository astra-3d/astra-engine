---
title: "Panel"
description: "A panel of the window that is not the editor's own, see Project::panel."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/panel.rs"
generated: true
---

# Panel

```rust
use ae_editor::Panel;
```

A panel of the window that is not the editor's own, see [`Project::panel`](project.md#panel).

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A panel with a name that no other one has. |
| [`own_screen`](#own_screen) | The panel fills the window, below a tab for each file that is open in it. |
| [`mode`](#mode) | The panel is a mode of the scene, such as painting. |
| [`mode_of`](#mode_of) | The panel is a [`mode`](panel.md#mode) for a kind of part, such as paint. |
| [`opens`](#opens) | Files with these endings open in the panel, instead of in a program for code. |

### new

```rust
fn new(
    name: &'static str,
    icon: Icon,
    body: impl Fn(Desk) -> Element + Send + Sync + 'static,
) -> Self
```

A panel with a name that no other one has. `body` makes what is in it, once for each
window. It is not seen at first, so that dear things should wait until they are drawn.

**Parameters**

- `name`: `&'static str`
- `icon`: [`Icon`](icon.md)
- `body`: [`impl Fn(Desk) -> Element + Send + Sync + 'static`](desk.md)

**Returns** `Self`

### own_screen

```rust
fn own_screen(self) -> Self
```

The panel fills the window, below a tab for each file that is open in it. That is for work
that needs room and not the scene, such as graphs.

**Returns** `Self`

### mode

```rust
fn mode(self) -> Self
```

The panel is a mode of the scene, such as painting. It has a button above the scene, and is
seen beside it only while the mode is on. See [`Desk::is_on`](desk.md#is_on).

**Returns** `Self`

### mode_of

```rust
fn mode_of(self, part: &'static str) -> Self
```

The panel is a [`mode`](panel.md#mode) for a kind of part, such as paint. Its button is not
above the scene, but beside the name of that part in the inspector.

**Parameters**

- `part`: `&'static str`

**Returns** `Self`

### opens

```rust
fn opens(self, endings: &'static [&'static str]) -> Self
```

Files with these endings open in the panel, instead of in a program for code. The panel
gets them from [`Desk::file`](desk.md#file).

**Parameters**

- `endings`: `&'static [&'static str]`

**Returns** `Self`

## Traits

`Clone`
