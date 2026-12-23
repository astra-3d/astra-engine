---
title: "Picker"
description: "Finds what is under the pointer, in the places where the last frame showed it."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/pick.rs"
generated: true
---

# Picker

```rust
use astra_engine_client::prelude::*;
```

Finds what is under the pointer, in the places where the last frame showed it.

```rust
fn point(picker: Picker, window: Res<MainWindow>, input: Res<Input>) {
    let Some(pointer) = input.pointer() else { return };
    let Some((from, direction)) = picker.ray(window.size(), pointer) else { return };
    if let Some(hit) = picker.cast(from, direction, 1e5) {
        println!("{:?} at {} m", hit.entity, hit.distance);
    }
}
```

Terrain is not part of it. Cast the same ray there too, and take what is nearer.

## Functions

### ray

```rust
fn ray(&self, size: [u32; 2], pixel: [f32; 2]) -> Option<(Position, Vec3)>
```

The ray through a pixel of a picture of this size: where the camera is, and the
direction. None without a camera.

**Parameters**

- `size`: `[u32; 2]`
- `pixel`: `[f32; 2]`

**Returns** [`Option<(Position, Vec3)>`](../ae-world/position.md)

### cast

```rust
fn cast(&self, from: Position, direction: Vec3, reach: f32) -> Option<Hit>
```

The first entity with a [`MeshInstance`](meshinstance.md) that a ray meets.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `direction`: `Vec3`
- `reach`: `f32`

**Returns** [`Option<Hit>`](hit.md)

## Traits

`ReadOnlySystemParam`, `SystemParam`
