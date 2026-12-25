---
title: "Grounds"
description: "Ground that is not made of meshes, such as terrain."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/others.rs"
generated: true
---

# Grounds

```rust
use astra_engine_client::render::Grounds;
```

Ground that is not made of meshes, such as terrain. [`Picker`](picker.md) does not know it.

## Functions

### add

```rust
fn add(&mut self, cast: CastGround)
```

Adds some, once for each gem.

**Parameters**

- `cast`: [`CastGround`](index.md#castground)

### cast

```rust
fn cast(world: &World, from: Position, direction: Vec3, reach: f32) -> Option<Hit>
```

The nearest ground that a ray meets.

**Parameters**

- `world`: `&World`
- `from`: [`Position`](../ae-world/position.md)
- `direction`: `Vec3`
- `reach`: `f32`

**Returns** [`Option<Hit>`](hit.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
