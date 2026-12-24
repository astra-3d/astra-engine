---
title: "Casts"
description: "Rays of all kinds, for Me and for One of a crowd."
kind: "trait"
package: "ae-gem-physics"
source: "gems/physics/shared/src/scene/cast.rs"
generated: true
---

# Casts

```rust
use ae_gem_physics::Casts;
```

Rays of all kinds, for [`Me`](../ae-script/me.md) and for [`One`](../ae-script/one.md) of a crowd.

## What it needs

### cast

```rust
fn cast(&self, way: Vec3, reach: f32) -> Cast<'_>
```

A ray from its place along a way, up to a distance.

**Parameters**

- `way`: `Vec3`
- `reach`: `f32`

**Returns** [`Cast<'_>`](cast.md)

### cast_to

```rust
fn cast_to(&self, place: Vec3) -> Cast<'_>
```

A ray from its place to another one, to know whether something is between them.

**Parameters**

- `place`: `Vec3`

**Returns** [`Cast<'_>`](cast.md)
