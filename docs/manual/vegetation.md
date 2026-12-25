---
title: "Vegetation"
description: "Grass, bushes, trees and rocks by the million: painted with a brush, or grown by rules."
---

# Vegetation

Plants are copies of models that stand on land or on other things. They are no objects of the scene, so there can be millions of them. Everything here works for rocks and rubbish as well. In Unreal this is Foliage, and in Unity the trees and details of a Terrain.

Add the gem to the game:

```rust,no_run
use ae_gem_vegetation_client::VegetationGem;
use astra_engine_client::prelude::*;

fn game() -> App {
    let mut app = App::new();
    app.add_gem(VegetationGem::default());
    app
}
```

The editor gets its mode with `.panel(ae_gem_vegetation_editor::panel())` in the project.

## Kinds of plants

Choose the mode **Vegetation** above the scene, and add a kind with the plus beside **Plants**. It asks for a model of the project. The first one also writes a folder into `plants/` and puts an object with the part **Plants** into the scene.

A click on a kind shows its values and puts it alone into the brush. The small brush beside the name puts it there together with others, for a mixed meadow.

| Value | What it means |
|---|---|
| Models | One of them is taken by chance for each plant |
| On 100 m² | How many there are when it is as dense as it gets |
| Apart | Two of a kind are never nearer than this |
| Size | The smallest and the largest, as a factor |
| Turned | Each looks another way |
| Leaning | How far they lean at most, by chance |
| Straight on slopes | 0 % stands upright, 100 % stands straight on the slope |
| Deeper | How far they are in the ground |
| Seen up to | They get smaller towards this distance, and are gone there |
| Slope, Lowest, Highest | Where they like it |
| Free between groups, Groups | How much ground stays free, and how large groups are |
| Ground | Only on these layers of the land. None chosen means all |

All values also reach the plants that are there already, except those that say where plants come: density, distance, slope, height, groups and ground. These count for new strokes, and for plants that grow by themselves.

**Trunk** is an upright cylinder that bodies and characters run into: its radius, and its height. With a radius of 0 they go through. For this, the game needs `SolidPlantsGem::default()` of `ae_gem_vegetation`, whose feature `physics` has to be on.

## Brushes

| Tool | What it does |
|---|---|
| Paint plants | Adds plants until they are as dense as they should be. With Shift it takes them away |
| Plant one | Puts one where you click |
| Take plants away | Only the kinds in the brush |
| Turn plants into these | Others become plants of the kinds in the brush |
| Move a plant | Takes the nearest one along |
| Let them grow again | Where you took plants away that grow by themselves, they come back |

`[` and `]` change the radius. **On land** and **On objects** say what new plants may stand on. Those on land go along when you shape it later. Those on objects stay where they are if the object moves.

Every stroke is saved by itself, in the background.

## Plants that grow by themselves

Switch on **Automatic**, and the kind grows wherever its values allow it. That needs no room on the disk: the same place always gives the same plants, on every computer. The brush can still take some away or add more.

## The same in code

```rust,no_run
use ae_gem_vegetation::{Garden, PlantKind};

fn main() -> std::io::Result<()> {
    let fern = PlantKind {
        name: "fern".into(),
        models: vec!["models/fern.glb".into()],
        density: 40.0,
        grows: true,
        ..PlantKind::default()
    };
    Garden::create("plants/meadow", vec![fern])?;
    Ok(())
}
```
