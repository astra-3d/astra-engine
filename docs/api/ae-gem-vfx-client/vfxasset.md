---
title: "VfxAsset"
description: "One checked effect."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/asset.rs"
generated: true
---

# VfxAsset

```rust
use ae_gem_vfx_client::VfxAsset;
```

One checked effect. Insert it in the client before render startup.

## Functions

| Name | What it does |
|---|---|
| [`lit`](#lit) | Receive the ambient, sun and local light of the scene. |
| [`on_ground`](#on_ground) | Use the fixed terrain installed before startup. |
| [`load`](#load) | Load from a game-controlled path during loading. |
| [`from_bytes`](#from_bytes) | Check an embedded or already loaded .avfx file. |

### lit

```rust
fn lit(self) -> Self
```

Receive the ambient, sun and local light of the scene. By default the
effect emits its own light. Lightning stays emissive in either case.

**Returns** `Self`

### on_ground

```rust
fn on_ground(self) -> Option<Self>
```

Use the fixed terrain installed before startup. Only particles have
trajectories. Lightning still uses the colliders in its file.

**Returns** `Option<Self>`

### load

```rust
fn load(id: EffectId, path: impl AsRef<Path>) -> Result<Self>
```

Load from a game-controlled path during loading.

#### Errors

Returns the file error, or InvalidData for a rejected effect.

**Parameters**

- `id`: [`EffectId`](../ae-gem-vfx/effectid.md)
- `path`: `impl AsRef<Path>`

**Returns** `Result<Self>`

### from_bytes

```rust
fn from_bytes(id: EffectId, bytes: &[u8]) -> Result<Self>
```

Check an embedded or already loaded .avfx file.

#### Errors

Rejects invalid files and effects outside the single-emitter live profile.

**Parameters**

- `id`: [`EffectId`](../ae-gem-vfx/effectid.md)
- `bytes`: `&[u8]`

**Returns** `Result<Self>`

## Traits

`Component`, `Resource`
