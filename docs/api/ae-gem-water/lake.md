---
title: "Lake"
description: "A lake."
kind: "component"
package: "ae-gem-water"
source: "gems/water/shared/src/lake.rs"
generated: true
---

# Lake

```rust
use ae_gem_water::Lake;
```

A lake. Spawn it as an entity, or give it to [`Bodies`](bodies.md). It does not change;
to change it, make another. Copies share their points.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A lake around the middle of a sector. |
| [`sector`](#sector) | The sector whose middle its points are given from. |
| [`level`](#level) | The height of the water at rest, in metres above 0. |
| [`deepest`](#deepest) | How deep it is at most, in metres. |
| [`longest`](#longest) | The length of its longest waves, in metres. |
| [`area`](#area) | How large its surface is, in square metres. |
| [`bounds`](#bounds) | The lowest and the highest x and z of its outline, from the middle of its sector. |
| [`banks`](#banks) | Its banks: the outline and then the islands. |
| [`distance`](#distance) | How many metres it is from a place to the bank. |
| [`detail`](#detail) | The detail that shows the waves of this lake. |
| [`mesh`](#mesh) | The surface as triangles. |

### new

```rust
fn new(sector: Sector, shape: LakeShape) -> Result<Self, Refused>
```

A lake around the middle of a sector.

#### Errors

If a number is not one or cannot be, if banks cross each other, or if an island is not
in the water.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)
- `shape`: [`LakeShape`](lakeshape.md)

**Returns** [`Result<Self, Refused>`](refused.md)

### sector

```rust
fn sector(&self) -> Sector
```

The sector whose middle its points are given from.

**Returns** [`Sector`](../ae-world/sector.md)

### level

```rust
fn level(&self) -> f32
```

The height of the water at rest, in metres above 0.

**Returns** `f32`

### deepest

```rust
fn deepest(&self) -> f32
```

How deep it is at most, in metres.

**Returns** `f32`

### longest

```rust
fn longest(&self) -> f32
```

The length of its longest waves, in metres.

**Returns** `f32`

### area

```rust
fn area(&self) -> f32
```

How large its surface is, in square metres.

**Returns** `f32`

### bounds

```rust
fn bounds(&self) -> [[f32; 2]; 2]
```

The lowest and the highest x and z of its outline, from the middle of its sector.

**Returns** `[[f32; 2]; 2]`

### banks

```rust
fn banks(&self) -> impl Iterator<Item = &[[f32; 2]]>
```

Its banks: the outline and then the islands. With water on the left, seen from above
with x to the right and z up.

**Returns** `impl Iterator<Item = &[[f32; 2]]>`

### distance

```rust
fn distance(&self, position: Position) -> f32
```

How many metres it is from a place to the bank. Negative outside. This looks at all
points; [`Waters`](waters.md) is faster.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)

**Returns** `f32`

### detail

```rust
fn detail(&self) -> Detail
```

The detail that shows the waves of this lake.

**Returns** [`Detail`](detail.md)

### mesh

```rust
fn mesh(&self, detail: Detail) -> WaterMesh
```

The surface as triangles. It follows the banks exactly, and gets coarser away from them.

It does not depend on where a camera is, so points never jump.

**Parameters**

- `detail`: [`Detail`](detail.md)

**Returns** [`WaterMesh`](watermesh.md)

## Traits

`Clone`, `Component`, `Debug`, `From`, `PartialEq`
