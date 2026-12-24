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

### beside_the_scene

```rust
fn beside_the_scene(self) -> Self
```

The panel is used together with the scene, so it opens where the inspector is and not over
the scene.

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
