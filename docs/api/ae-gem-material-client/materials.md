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
| [`shows_paint`](#shows_paint) | Whether materials of a file show what brushes put on things. |
| [`paint_layers`](#paint_layers) | The four kinds of paint, as the material of a file calls them. |
| [`land_layers`](#land_layers) | The same for the eight layers of land. |
| [`file_of`](#file_of) | The file that a material is from. |
| [`change`](#change) | Shows a file as if it had this in it, until it changes on the disk. |
| [`give`](#give) | Brings a node along, or a graph, for every project with this gem: the text of a `.wgsl` or an `.amaterial` file, under a name like a path that no project has. |
| [`set_quality`](#set_quality) | Makes all graphs again for another quality, with the next frame that is ready. |
| [`library`](#library) | What graphs here can use. |
| [`open`](#open) | Sets the folder in which the files are. |
| [`shared`](#shared) | The material of a file, for everything that has it. |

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

### shows_paint

```rust
fn shows_paint(&self, file: &str) -> Option<bool>
```

Whether materials of a file show what brushes put on things. None if it is not in use.

**Parameters**

- `file`: `&str`

**Returns** `Option<bool>`

### paint_layers

```rust
fn paint_layers(&self, file: &str) -> &[Layer]
```

The four kinds of paint, as the material of a file calls them. The number of each is
[`Brush::kind`](brush.md#kind). There are none if the material does not look at paint,
or if the file is not in use; [`shared`](materials.md#shared) makes it so.

**Parameters**

- `file`: `&str`

**Returns** [`&[Layer]`](layer.md)

### land_layers

```rust
fn land_layers(&self, file: &str) -> &[Layer]
```

The same for the eight layers of land.

**Parameters**

- `file`: `&str`

**Returns** [`&[Layer]`](layer.md)

### file_of

```rust
fn file_of(&self, material: MaterialId) -> Option<&str>
```

The file that a material is from.

**Parameters**

- `material`: [`MaterialId`](../ae-render/materialid.md)

**Returns** `Option<&str>`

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

### set_quality

```rust
fn set_quality(&mut self, scene: &mut Scene, quality: Quality)
```

Makes all graphs again for another quality, with the next frame that is ready. Only those
with a node "By quality" get another shader.

**Parameters**

- `scene`: [`&mut Scene`](../ae-render/scene.md)
- `quality`: [`Quality`](quality.md)

### library

```rust
fn library(&self) -> &Library
```

What graphs here can use.

**Returns** [`&Library`](library.md)

### open

```rust
fn open(&mut self, folder: &Path)
```

Sets the folder in which the files are. A scene from a file does that by itself, so this
is for materials without one, or before it is shown.

**Parameters**

- `folder`: `&Path`

### shared

```rust
fn shared(&mut self, scene: &mut Scene, file: &str) -> MaterialId
```

The material of a file, for everything that has it. It stays the same when the file
changes.

**Parameters**

- `scene`: [`&mut Scene`](../ae-render/scene.md)
- `file`: `&str`

**Returns** [`MaterialId`](../ae-render/materialid.md)

## Traits

`Component`, `Default`, `Resource`
