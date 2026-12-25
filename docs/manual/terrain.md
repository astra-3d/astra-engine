---
title: "Terrain"
description: "Land that is shaped with brushes or comes from pictures, from one valley to a whole country."
---

# Terrain

Land is ground of any size: hills, valleys, coasts. It is loaded around the camera, so a world of 512 km starts as fast as one of 1 km. In Unreal this is a Landscape, and in Unity a Terrain.

Add the gem to the game:

```rust,no_run
use ae_gem_terrain_client::TerrainGem;
use astra_engine_client::prelude::*;

fn game() -> App {
    let mut app = App::new();
    app.add_gem(TerrainGem::default());
    app
}
```

For things that fall on it and characters that walk on it, add `SolidLandGem::default()` of `ae_gem_terrain` too. The editor gets its mode with `.panel(ae_gem_terrain_editor::panel())` in the project.

## New land

Choose the mode **Terrain** above the scene. While the scene has no land, the panel asks how large it should be, and for its lowest and highest place. The nearer these two are, the finer the steps between heights: with 1,000 m between them a step is 1/64 m.

**Make land** writes a folder into `land/` of the project and puts an object with the part **Land** into the scene. Level ground takes no room on the disk. Only what you shape is written.

If the project has a file `land.amaterial`, the land gets that [material](materials.md). Any other one can be chosen in the inspector.

## Brushes

| Tool | What it does |
|---|---|
| Raise | Raises the ground, and lowers it with Shift |
| Smooth | Takes away what is rough |
| Flatten | Brings the ground to one height |
| Ramp | A way up from one place to another |
| Terraces | Steps, one above the other |
| Noise | Makes ground rough that is too smooth |
| Loose ground slides | Steep ground falls until it can rest |
| Rain washes out | Water carries ground down into valleys |
| Back to level ground | Undoes all shaping under the brush |
| Make a hole, close holes | For caves and cellars. Bodies fall through |
| Paint a layer | Grass, rock, sand and the others |
| Road | Hold the button, draw where it goes, and let go. It goes up and down evenly, through hills and over valleys |
| River bed | The same with a depth. It has no water by itself |
| Stamp | Puts a piece of land, or a picture in grey, on the ground. With Shift it is pressed in |
| Take a square away | Removes a square kilometre, with everything on it. Undo brings it back |

**Roads and river beds** have a **Width**, and **Slopes** beside them in which the ground bends to meet them. **Steepest** says how much they climb at most, and **Paint** gives them a layer. White lines show where one will go while you draw.

The dot of a brush is where the pointer touches the ground. The outer line is its edge, and it has all its strength inside of the inner one. What is behind a hill is faint.

**A stamp** is taken with the first click, or from a picture with the folder button. Every other click puts it down, as large as the brush. **Height** says how high it gets.

**Only some ground** binds the brush to slopes and heights. A brush of 2 km that paints rock where it is steeper than 35° does in a few strokes what would take an hour by hand.

**Larger land** adds level ground along a side. So a world can begin small and grow.

`[` and `]` change the radius. **Softness** says how much weaker the brush gets towards its edge, and **Edge** in which way. Undo and redo are beside the name of the tool. Every stroke is saved by itself, in the background.

## Heights from a picture

**Choose heights** takes a file of the project, or any other one:

- **PNG** with 8 or 16 bits. With 8 bits there are only 256 heights, which looks like stairs.
- **RAW** and **R16**: 16-bit numbers, the lowest byte first, in a square.
- **TIFF**, also GeoTIFF with elevations of the real world, as many countries offer them for free. It says itself how large it is and how high places are.

**Tiles** are found by their names: choose `alps_x0_y0.png`, and `alps_x1_y0.png` and all others beside it come along. They may have their edges in common or not.

Then the panel shows how many heights there are. Set how many metres are between two of them, and which heights black and white are. **Masks** are grey pictures of the same land that say where a layer is. Without any, steep ground becomes rock and all else grass.

**Import** makes the land in the background. Files are read piece by piece, so they can be larger than the memory. Where a source has only one height every 30 m, finer ground is made from it while you come near, and takes no room on the disk.

**Write a picture**, beside undo, writes heights or a layer for other programs: as PNG, or as raw numbers if the name ends with `.r16`.

## The same in code

```rust,no_run
use ae_gem_terrain::{Import, cook};

fn main() -> std::io::Result<()> {
    let mut heights = Import::open("alps_x0_y0.png")?;
    heights.spacing = [2.0, 2.0];
    heights.range = [200.0, 3400.0];
    let area = heights.area().expect("not too large");
    cook(&heights, area, heights.scale(), "land/alps")?;
    Ok(())
}
```
