---
title: "ae-gem-terrain"
description: "A gem with land made of heights: its files, its import from Astra Terrain, and questions about it."
source: "gems/terrain/shared"
generated: true
---

# ae-gem-terrain

Land made of heights, in a world without an edge.

[`cook`](index.md#cook) turns a [`Source`](source.md) into files, and [`Land`](land.md) reads them. A source is a function,
or an [`Export`](export.md) of Astra Terrain. [`Relief`](relief.md) answers how high the ground is, and where a
ray meets it.

The land is cut into square pages of 128 × 128 quads. At level 0 a quad is 2 m wide, and
each level doubles that. The four pages of a level below a page cover the same ground.

With the feature `physics`, `SolidLandGem` lets bodies and characters of `ae-gem-physics` stand
on it.

## Network

Nothing here replicates or persists. The files are assets: they are cooked once, and
servers and clients read the same ones.

## Structs

| Name | What it is |
|---|---|
| [`Area`](area.md) | A rectangle of sectors. |
| [`Export`](export.md) | Land that Astra Terrain exported with its node Export World, set to Godot. |
| [`Import`](import.md) | Land from a grey picture: PNG with 8 or 16 bits, RAW and R16 with 16 bits, or TIFF, also those with elevations of the real world. |
| [`ImportGround`](importground.md) | A part of an [`Import`](import.md). |
| [`Land`](land.md) | Land in a folder. |
| [`LandBrush`](landbrush.md) | Where and how much something is changed. |
| [`LandFile`](landfile.md) | Shows land from a folder. |
| [`Only`](only.md) | Ground that a brush is bound to, for [`LandBrush::only`](landbrush.md#only). |
| [`Page`](page.md) | The land of one page. |
| [`PageId`](pageid.md) | Names a page. |
| [`Press`](press.md) | How a [`Stamp`](stamp.md) is put on land. |
| [`Relief`](relief.md) | The heights of the pages that are loaded. |
| [`Scale`](scale.md) | What the numbers in pages mean. |
| [`Sculptor`](sculptor.md) | Changes [`Land`](land.md), stroke by stroke, and takes strokes back. |
| [`ShownLand`](shownland.md) | The land that is there now, for whoever draws it or makes it solid. |
| [`SolidLandGem`](solidlandgem.md) | Makes land solid around everything with a [`Body`](../ae-gem-physics/body.md), for servers and clients. |
| [`SolidPage`](solidpage.md) | On the entities with the [`Collider`](../ae-gem-physics/collider.md)s of land, so that a game knows what was hit. |
| [`Stamp`](stamp.md) | A form of the ground in a square, from land or from a picture, for [`Sculptor::stamp`](sculptor.md#stamp). |
| [`Way`](way.md) | A road, a path or the bed of a river, for [`Sculptor::way`](sculptor.md#way). |

## Enums

| Name | What it is |
|---|---|
| [`Falloff`](falloff.md) | How a brush gets weaker towards its edge. |
| [`Flattens`](flattens.md) | Which places [`Tool::Flatten`](tool.md#flatten) changes. |
| [`Picture`](picture.md) | What is written by [`Land::export`](land.md#export). |
| [`Tool`](tool.md) | What a touch of the brush does. |

## Traits

| Name | What it is |
|---|---|
| [`Ground`](ground.md) | Land around one sector. |
| [`Source`](source.md) | Land that can be cooked. |

## Functions

### add_land_part

```rust
fn add_land_part(app: &mut App)
```

Adds the part, and opens the land of a scene. The gems that draw land or make it solid do this
themselves; it can be done twice.

**Parameters**

- `app`: [`&mut App`](../ae-app/app.md)

### cook

```rust
fn cook<S: Source>(
    source: &S,
    area: Area,
    scale: Scale,
    folder: impl AsRef<Path>,
) -> Result<Land>
```

Writes the land of an area into a folder, which must be empty or not exist yet.

#### Errors

If the folder has something in it, or if reading the source or writing fails.

**Parameters**

- `source`: `&S`
- `area`: [`Area`](area.md)
- `scale`: [`Scale`](scale.md)
- `folder`: `impl AsRef<Path>`

**Returns** [`Result<Land>`](land.md)

### follow_land

```rust
fn follow_land(
    files: Query<'_, '_, (Entity, Ref<'_, LandFile>)>,
    scene: Option<Res<'_, Shown>>,
    shown: ResMut<'_, ShownLand>,
)
```

Opens the land of the scene when it is another one.

**Parameters**

- `files`: [`Query<'_, '_, (Entity, Ref<'_, LandFile>)>`](landfile.md)
- `scene`: [`Option<Res<'_, Shown>>`](../ae-scene/shown.md)
- `shown`: [`ResMut<'_, ShownLand>`](shownland.md)

## Constants

### LAND

```rust
const LAND: &str = "land";
```

The key of the part for land.

### LAYERS

```rust
const LAYERS: [&str; 8] = _;
```

The ground layers, in the order of the weights in a page.

### LEVELS

```rust
const LEVELS: u8 = 8;
```

How many levels there are. A page of the last is 32 km wide.

### PAGE_QUADS

```rust
const PAGE_QUADS: usize = 128;
```

Quads along a side of a page. It has one more height than that, because neighbours both
have the heights on their common edge.

### SPACING

```rust
const SPACING: f32 = 2.0;
```

The width of a quad at level 0, in metres.

### WEIGHT_QUADS

```rust
const WEIGHT_QUADS: usize = _;
```

Weights of ground layers are half as dense as heights.
