---
title: "ae-gem-vegetation"
description: "Plants, rocks and whatever else stands on land by the million: painted, or grown by rules."
source: "gems/vegetation/shared"
generated: true
---

# ae-gem-vegetation

Plants, rocks and whatever else stands on land by the million: painted with a brush, or grown
by rules.

A [`Garden`](garden.md) is a folder with the [`PlantKind`](plantkind.md)s and with every plant that somebody has
painted. Those that grow by rules are in no file: the same place gives the same plants on
every computer, so a whole country of grass takes no room. [`Grower`](grower.md) says which plants stand
in a cell, and [`Gardener`](gardener.md) has the brushes.

A plant that was painted on land knows no height of its own. If the land is shaped later, it
goes along. How large plants are, how they lean and which way they look comes from the values
of their kind, so a change of those reaches all that are there.

Drawing is in `ae-gem-vegetation-client`, and the mode of the editor in
`ae-gem-vegetation-editor`.

## Network

Nothing here replicates. Every computer has the same files, and gets the same plants from them.

## Structs

| Name | What it is |
|---|---|
| [`CellId`](cellid.md) | A square of ground with a power of two times 32 m on each side, up to 256 m. |
| [`Garden`](garden.md) | The plants of a world, in a folder. |
| [`Gardener`](gardener.md) | Paints plants into a [`Garden`](garden.md), and takes them away again. |
| [`Grower`](grower.md) | Says which plants stand where. |
| [`Placed`](placed.md) | A plant that stands somewhere. |
| [`Plant`](plant.md) | One that was painted. |
| [`PlantKind`](plantkind.md) | A kind of plant, or of rocks, or of anything else that stands around in large numbers. |
| [`PlantsFile`](plantsfile.md) | Shows the plants of a folder. |
| [`ShownPlants`](shownplants.md) | The garden that is there now. |
| [`SolidPlant`](solidplant.md) | On the entities with the [`Collider`](../ae-gem-physics/collider.md)s of plants, so that a game knows what was hit. |
| [`SolidPlantsGem`](solidplantsgem.md) | Makes plants solid around everything with a [`Body`](../ae-gem-physics/body.md), for servers and clients. |
| [`Taken`](taken.md) | A plant in somebody's hand. |

## Enums

| Name | What it is |
|---|---|
| [`Onto`](onto.md) | What plants are put on. |
| [`Surface`](surface.md) | What is at a place, for [`Onto::Any`](onto.md#any). |

## Functions

### add_plants_part

```rust
fn add_plants_part(app: &mut App)
```

Adds the part. The gems for plants do this themselves; it can be done twice.

**Parameters**

- `app`: [`&mut App`](../ae-app/app.md)

### follow_plants

```rust
fn follow_plants(
    files: Query<'_, '_, (Entity, Ref<'_, PlantsFile>)>,
    scene: Option<Res<'_, Shown>>,
    shown: ResMut<'_, ShownPlants>,
)
```

Opens the garden of the scene when it is another one.

**Parameters**

- `files`: [`Query<'_, '_, (Entity, Ref<'_, PlantsFile>)>`](plantsfile.md)
- `scene`: [`Option<Res<'_, Shown>>`](../ae-scene/shown.md)
- `shown`: [`ResMut<'_, ShownPlants>`](shownplants.md)

## Constants

### PLANTS

```rust
const PLANTS: &str = "plants";
```

The key of the part for plants.
