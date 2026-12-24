---
title: "Triangles"
description: "The triangles of a Shape::Mesh."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Triangles

```rust
use ae_gem_physics::Triangles;
```

The triangles of a [`Shape::Mesh`](shape.md#mesh).

## Fields

### points

`Vec<Vec3>`

The corners.

### corners

`Vec<[u32; 3]>`

Three corners for each triangle, against the clock as seen from outside.

## Functions

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, ModelError>
```

Reads those of a `.gltf` or `.glb` file, as the renderer draws them from near: of several
versions it takes the one with the most. Bones do not move them.

#### Errors

If the file cannot be read, is damaged or has something other than triangles.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, ModelError>`](modelerror.md)

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
