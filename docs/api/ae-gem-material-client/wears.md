---
title: "Wears"
description: "The materials of an entity with a MeshInstance, in place of those of its mesh."
kind: "component"
package: "ae-gem-material-client"
source: "gems/material/client/src/part.rs"
generated: true
---

# Wears

```rust
use ae_gem_material_client::Wears;
```

The materials of an entity with a [`MeshInstance`](../ae-render/meshinstance.md), in place of those of its mesh. They go with
the component.

An entity that gets it also gets `Worn`.

## Fields

### file

`String`

The file for all of it, by its path in the project. Without one, it keeps its own.

### parts

`Vec<String>`

Files for single parts of the mesh, in their order. An empty one is as [`file`](wears.md#file).

## Traits

`Clone`, `Component`, `Debug`, `Default`, `PartialEq`
