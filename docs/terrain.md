# Terrain: the plan

Asked for on 2026-12-25: a mode for terrain in the editor, import, land made of tiles, and sizes far above 512 × 512 km, up to the real world. What is built today is in [Architecture](architecture.md#terrain). This page says what comes next. Everything is our own design; code of other engines is not a source.

## What there is, and what is missing

| | Today | Missing |
|---|---|---|
| Place | Sectors with 32-bit numbers, so there is no edge | The land is flat. A planet needs the ground to bend |
| Drawing | Pages of eight levels around the camera, 1.4 ms at 2560 × 1440 on an Apple M4 | Levels for views from much higher up |
| Files | Every page is written in full, 100 KB each | 512 × 512 km need about 550 GB |
| Import | Only the export of Astra Terrain | Height pictures, raw files, tiles, real elevation data |
| Editing | None. Land is not a part of a scene either | All of it |
| Finest detail | 2 m between heights | 0.5 m or less where players walk |

## The main idea: store only what is known

A map of 512 km has 65 billion heights at 2 m. Nobody makes them by hand, and no source has them. So land is a stack:

1. **Base.** Pages from an import, at the detail that the source really has. Elevation data of the whole earth has about 30 m.
2. **Detail.** Finer pages are not on the disk. They are made from the page above them, and from rules such as ridges on steep ground, when the camera comes near. The same place gives the same heights on every computer, or servers and clients would not agree about the ground.
3. **Edits.** What somebody shapes or paints is stored as a difference, only for the pages that were touched. It stays when the base is imported again.

Pages on the disk are compressed without loss. Heights that are close to each other differ little, so that is a large gain; how large has to be measured on real land.

A page asks for the best that there is, so a world can have 30 m for most of its ground, 1 m around cities, and hand-made valleys, all at once.

## Stages

1. **Land in a scene, and its mode.** Land becomes a part of an object, seen in the scene and the game. The mode has: make new land, raise and lower, smooth, flatten, ramps, noise, paint layers, holes, undo. A brush of 100 m has to follow the pointer without delay.
2. **Import and export.** 16-bit PNG, RAW/R16 and GeoTIFF, one file or a grid of tiles with names such as `x3_y7`. Masks become layers. The mode shows the size and the range of heights before anything is written.
3. **Files that fit.** Compression, base with detail that is made, edits as differences, and an index that does not list every sector. Goal: open 512 × 512 km at once, and store little more than what its source had.
4. **Rules instead of brushes.** Layers by height, slope and water; erosion; roads and rivers as curves that shape the ground below them; plants and rocks spread by rules. Rules do not change what was made by hand.
5. **A planet.** More levels, ground that bends, and seams between the faces of the globe. Flat worlds go on as they are.

Each stage ends with a benchmark, pictures in motion, and a comparison with what Unreal's landscape mode offers for it.

## What is not decided

- How land on a globe is cut into pages. It decides how much is stretched near the corners.
- Names for the layers of land and the kinds of paint. They are "First" to "Fourth" in the brush today, and should come from the material.
- Whether erosion runs on the GPU. Then servers need its result as files, since GPUs do not all round alike.
