---
title: "Scene"
description: "Everything there is to draw."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# Scene

```rust
use astra_engine_client::prelude::*;
```

Everything there is to draw.

## Functions

| Name | What it does |
|---|---|
| [`add_model`](#add_model) | Adds the shape, the materials and the textures of a model. |
| [`cast`](#cast) | The first instance that a ray meets, and how far away in metres that is. |
| [`triangles_near`](#triangles_near) | The triangles of a mesh whose boxes reach into a sphere, for a mesh that is scaled by this. |
| [`add_texture`](#add_texture) | Adds a texture. |
| [`add_kind`](#add_kind) | Adds a kind of material, or nothing if there are [`MAX_KINDS`](index.md#max_kinds) already. |
| [`look_of`](#look_of) | The kind of a material, and what it is. |
| [`holes_kind`](#holes_kind) | The plain kind with holes where the opacity is less than `cut`, seen from both sides, such as for leaves. |
| [`see_through_kind`](#see_through_kind) | The plain kind that things are seen through, as much as its opacity says. |
| [`set_kind`](#set_kind) | Changes how everything of a kind looks. |
| [`add_material`](#add_material) | Adds a material. |
| [`set_material`](#set_material) | Changes how everything with this material looks. |
| [`set_words`](#set_words) | Sets what a material has for its kind: decimal numbers as their bits, and textures as [`TextureId::word`](textureid.md#word). |
| [`change_words`](#change_words) | Changes some of the words that a material has, from `at` on. |
| [`dress`](#dress) | The same mesh with other materials for its primitives, or the last of them for the rest. |
| [`materials`](#materials) | The materials of the primitives of a mesh, as [`dress`](scene.md#dress) takes them. |
| [`add_mesh`](#add_mesh) | Adds a mesh. |
| [`rig`](#rig) | The bones of a mesh, if its model has some. |
| [`skin_way`](#skin_way) | What has to be added to the number of a corner to find its [`Skin`](skin.md), going round at the end of the numbers. |
| [`shape_head`](#shape_head) | The two words that stand in front of the weights of a face, for a mesh with shapes that blend. |
| [`bounds`](#bounds) | The ball that holds a mesh. |
| [`set_bounds`](#set_bounds) | Changes the ball that holds a mesh, for one whose bones reach further than its shape. |
| [`set_pose`](#set_pose) | Lets an instance have the bones at a place, as [`Posed`](posed.md) says, or none. |
| [`add_instance`](#add_instance) | Places a mesh in the scene. |
| [`move_instance`](#move_instance) | Moves an instance. |
| [`remove_instance`](#remove_instance) | Removes an instance. |
| [`instance_count`](#instance_count) | How many instances there are. |
| [`draw_count`](#draw_count) | How many draw calls the scene takes: one for each primitive of a mesh, no matter how many instances there are. |

### add_model

```rust
fn add_model(&mut self, model: Model) -> Result<MeshId, ModelError>
```

Adds the shape, the materials and the textures of a model.

#### Errors

If the shape cannot be drawn, or there is no room for the textures. Textures and
materials that were added before the error stay, unused.

**Parameters**

- `model`: [`Model`](model.md)

**Returns** [`Result<MeshId, ModelError>`](meshid.md)

### cast

```rust
fn cast(&self, from: Position, direction: Vec3, reach: f32) -> Option<(InstanceId, f32)>
```

The first instance that a ray meets, and how far away in metres that is. Like in the
picture, triangles are only there from their front.

This looks at every instance, which is meant for a few rays per frame.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `direction`: `Vec3`
- `reach`: `f32`

**Returns** [`Option<(InstanceId, f32)>`](instanceid.md)

### triangles_near

```rust
fn triangles_near(
    &self,
    mesh: MeshId,
    scale: Vec3,
    middle: Vec3,
    radius: f32,
) -> Vec<[Vec3; 3]>
```

The triangles of a mesh whose boxes reach into a sphere, for a mesh that is scaled by this.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)
- `scale`: `Vec3`
- `middle`: `Vec3`
- `radius`: `f32`

**Returns** `Vec<[Vec3; 3]>`

### add_texture

```rust
fn add_texture(&mut self, image: Image) -> Result<TextureId, ImageError>
```

Adds a texture.

#### Errors

Refuses an image of the wrong size, and more images than there is room for.

**Parameters**

- `image`: [`Image`](image.md)

**Returns** [`Result<TextureId, ImageError>`](textureid.md)

### add_kind

```rust
fn add_kind(&mut self, kind: Kind) -> Option<KindId>
```

Adds a kind of material, or nothing if there are [`MAX_KINDS`](index.md#max_kinds) already. Its shader is made
beside the game.

**Parameters**

- `kind`: [`Kind`](kind.md)

**Returns** [`Option<KindId>`](kindid.md)

### look_of

```rust
fn look_of(&self, material: MaterialId) -> (KindId, &Kind)
```

The kind of a material, and what it is.

#### Panics

If the material is from another scene.

**Parameters**

- `material`: [`MaterialId`](materialid.md)

**Returns** [`(KindId, &Kind)`](kindid.md)

### holes_kind

```rust
fn holes_kind(&mut self, cut: f32) -> Option<KindId>
```

The plain kind with holes where the opacity is less than `cut`, seen from both sides, such
as for leaves. None if there is no room for another kind.

**Parameters**

- `cut`: `f32`

**Returns** [`Option<KindId>`](kindid.md)

### see_through_kind

```rust
fn see_through_kind(&mut self, both_sides: bool) -> Option<KindId>
```

The plain kind that things are seen through, as much as its opacity says. None if there is no
room for another kind.

**Parameters**

- `both_sides`: `bool`

**Returns** [`Option<KindId>`](kindid.md)

### set_kind

```rust
fn set_kind(&mut self, id: KindId, kind: Kind)
```

Changes how everything of a kind looks. Until the new shader is ready, the old one is
drawn. Words that it needs have to be set before.

#### Panics

If it is the plain kind, or from another scene.

**Parameters**

- `id`: [`KindId`](kindid.md)
- `kind`: [`Kind`](kind.md)

### add_material

```rust
fn add_material(&mut self, material: Material) -> MaterialId
```

Adds a material.

#### Panics

If its kind is from another scene.

**Parameters**

- `material`: [`Material`](material.md)

**Returns** [`MaterialId`](materialid.md)

### set_material

```rust
fn set_material(&mut self, id: MaterialId, material: Material)
```

Changes how everything with this material looks.

#### Panics

If the material or its kind is from another scene.

**Parameters**

- `id`: [`MaterialId`](materialid.md)
- `material`: [`Material`](material.md)

### set_words

```rust
fn set_words(&mut self, id: MaterialId, words: &[u32])
```

Sets what a material has for its kind: decimal numbers as their bits, and textures as
[`TextureId::word`](textureid.md#word).

#### Panics

If the material is from another scene.

**Parameters**

- `id`: [`MaterialId`](materialid.md)
- `words`: `&[u32]`

### change_words

```rust
fn change_words(&mut self, id: MaterialId, at: usize, words: &[u32])
```

Changes some of the words that a material has, from `at` on. Only those are sent.

#### Panics

If the material is from another scene, or does not have so many words.

**Parameters**

- `id`: [`MaterialId`](materialid.md)
- `at`: `usize`
- `words`: `&[u32]`

### dress

```rust
fn dress(&mut self, mesh: MeshId, materials: &[MaterialId]) -> MeshId
```

The same mesh with other materials for its primitives, or the last of them for the rest.
It shares all triangles, so it costs next to nothing.

#### Panics

If there are no materials, or something is from another scene.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)
- `materials`: [`&[MaterialId]`](materialid.md)

**Returns** [`MeshId`](meshid.md)

### materials

```rust
fn materials(&self, mesh: MeshId) -> Vec<MaterialId>
```

The materials of the primitives of a mesh, as [`dress`](scene.md#dress) takes them.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)

**Returns** [`Vec<MaterialId>`](materialid.md)

### add_mesh

```rust
fn add_mesh(&mut self, mesh: &Mesh) -> Result<MeshId, MeshError>
```

Adds a mesh.

#### Errors

Refuses a mesh that the GPU could not draw.

**Parameters**

- `mesh`: [`&Mesh`](mesh.md)

**Returns** [`Result<MeshId, MeshError>`](meshid.md)

### rig

```rust
fn rig(&self, mesh: MeshId) -> Option<&Arc<Rig>>
```

The bones of a mesh, if its model has some.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)

**Returns** [`Option<&Arc<Rig>>`](rig.md)

### skin_way

```rust
fn skin_way(&self, mesh: MeshId) -> Option<u32>
```

What has to be added to the number of a corner to find its [`Skin`](skin.md), going round at the
end of the numbers. [`Posed`](posed.md) says where the shader looks for it.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)

**Returns** `Option<u32>`

### shape_head

```rust
fn shape_head(&self, mesh: MeshId) -> Option<[u32; 2]>
```

The two words that stand in front of the weights of a face, for a mesh with shapes that
blend. See [`SceneBuffers::set_faces`](scenebuffers.md#set_faces).

**Parameters**

- `mesh`: [`MeshId`](meshid.md)

**Returns** `Option<[u32; 2]>`

### bounds

```rust
fn bounds(&self, mesh: MeshId) -> (Vec3, f32)
```

The ball that holds a mesh. What is outside of the view is not drawn.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)

**Returns** `(Vec3, f32)`

### set_bounds

```rust
fn set_bounds(&mut self, mesh: MeshId, center: Vec3, radius: f32)
```

Changes the ball that holds a mesh, for one whose bones reach further than its shape.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)
- `center`: `Vec3`
- `radius`: `f32`

### set_pose

```rust
fn set_pose(&mut self, id: InstanceId, pose: Option<Posed>)
```

Lets an instance have the bones at a place, as [`Posed`](posed.md) says, or none.

**Parameters**

- `id`: [`InstanceId`](instanceid.md)
- `pose`: [`Option<Posed>`](posed.md)

### add_instance

```rust
fn add_instance(&mut self, mesh: MeshId, sector: Sector, matrix: Affine3A) -> InstanceId
```

Places a mesh in the scene. The matrix is relative to the middle of the sector.

Matrices that mirror are not supported yet: such an instance shows its back.

**Parameters**

- `mesh`: [`MeshId`](meshid.md)
- `sector`: [`Sector`](../ae-world/sector.md)
- `matrix`: `Affine3A`

**Returns** [`InstanceId`](instanceid.md)

### move_instance

```rust
fn move_instance(&mut self, id: InstanceId, sector: Sector, matrix: Affine3A)
```

Moves an instance. Setting the same place again costs the GPU nothing.

**Parameters**

- `id`: [`InstanceId`](instanceid.md)
- `sector`: [`Sector`](../ae-world/sector.md)
- `matrix`: `Affine3A`

### remove_instance

```rust
fn remove_instance(&mut self, id: InstanceId)
```

Removes an instance.

#### Panics

If it was removed before.

**Parameters**

- `id`: [`InstanceId`](instanceid.md)

### instance_count

```rust
fn instance_count(&self) -> usize
```

How many instances there are.

**Returns** `usize`

### draw_count

```rust
fn draw_count(&self) -> usize
```

How many draw calls the scene takes: one for each primitive of a mesh, no matter how
many instances there are.

**Returns** `usize`

## Traits

`Component`, `Debug`, `Default`, `Resource`
