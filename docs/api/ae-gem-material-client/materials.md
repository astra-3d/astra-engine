---
title: "Materials"
description: "The materials of the project that are in use, by their paths in it, such as materials/lava.amaterial."
kind: "resource"
package: "ae-gem-material-client"
source: "gems/material/client/src/files.rs"
generated: true
---

# Materials

```rust
use ae_gem_material_client::Materials;
```

The materials of the project that are in use, by their paths in it, such as
`materials/lava.amaterial`.

## Functions

| Name | What it does |
|---|---|
| [`mistake`](#mistake) | What is wrong with a file, if it is in use and its newest version cannot be drawn. |
| [`parameters`](#parameters) | What the materials of a file can set, if it is in use. |
| [`change`](#change) | Shows a file as if it had this in it, until it changes on the disk. |
| [`give`](#give) | Brings a node along, or a graph, for every project with this gem: the text of a `.wgsl` or an `.amaterial` file, under a name like a path that no project has. |
| [`library`](#library) | What graphs here can use. |

### mistake

```rust
fn mistake(&self, file: &str) -> Option<&Mistake>
```

What is wrong with a file, if it is in use and its newest version cannot be drawn.

**Parameters**

- `file`: `&str`

**Returns** [`Option<&Mistake>`](mistake.md)

### parameters

```rust
fn parameters(&self, file: &str) -> &[Parameter]
```

What the materials of a file can set, if it is in use.

**Parameters**

- `file`: `&str`

**Returns** [`&[Parameter]`](parameter.md)

### change

```rust
fn change(&mut self, scene: &mut Scene, file: &str, contents: &Contents)
```

Shows a file as if it had this in it, until it changes on the disk. That is for programs
that edit it. Nothing happens if the file is not in use.

**Parameters**

- `scene`: [`&mut Scene`](../ae-render/scene.md)
- `file`: `&str`
- `contents`: [`&Contents`](contents.md)

### give

```rust
fn give(&mut self, name: &str, text: &str)
```

Brings a node along, or a graph, for every project with this gem: the text of a `.wgsl` or
an `.amaterial` file, under a name like a path that no project has. The last function of
WGSL is the node.

```rust
// In `build` of the gem:
let mut materials = app.world_mut().get_resource_or_init::<Materials>();
materials.give("snow/sparkle.wgsl", "
    // Single grains that catch the light.
    //= size 0.01
    fn sparkle(at: Pixel, size: f32) -> f32 {
        return step(0.98, noise(at.world / size + at.eye * 9.0, 1.0));
    }
");
```

**Parameters**

- `name`: `&str`
- `text`: `&str`

### library

```rust
fn library(&self) -> &Library
```

What graphs here can use.

**Returns** [`&Library`](library.md)

## Traits

`Component`, `Default`, `Resource`
