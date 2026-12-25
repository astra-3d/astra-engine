---
title: "SunShadow"
description: "The shadows of the sun."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/shadow.rs"
generated: true
---

# SunShadow

```rust
use astra_engine_client::render::SunShadow;
```

The shadows of the sun. All surfaces read them.

## Fields

### is_on

`bool`

Whether things cast shadows.

## Functions

### layout

```rust
fn layout(first: u32, visibility: ShaderStages) -> [BindGroupLayoutEntry; 3]
```

The layouts of the map, its sampler and `Shadows`, for fragment shaders.

**Parameters**

- `first`: `u32`
- `visibility`: `ShaderStages`

**Returns** `[BindGroupLayoutEntry; 3]`

### entries

```rust
fn entries(&self, first: u32) -> [BindGroupEntry<'_>; 3]
```

What belongs into a group with the entries of [`layout`](sunshadow.md#layout). It stays the same.

**Parameters**

- `first`: `u32`

**Returns** `[BindGroupEntry<'_>; 3]`

## Traits

`Clone`, `Component`, `Debug`, `Resource`
