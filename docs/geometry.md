# Geometry without levels

The system is called **Regolith**, after the layer of loose rock and dust on the Moon: solid from far away, and grains close by. Of the [stages](#stages), solid things such as rocks and buildings are built, and so are plants, and both are streamed. What is hidden is left out. It casts shadows. A path of its own for tiny triangles was measured and [not built](#tiny-triangles). The goal is an open world of film assets, with trees of 200,000 triangles and scanned rocks, in which nobody ever sees a change of detail. It is to rival Nanite and is not a copy of it: papers and patents are the sources, code of other engines is not.

## Why not levels

A mesh with levels changes as a whole. Either the change is seen, or it comes so late that far too much is drawn. A hillside has one level from its foot to its top. Trees made of cards look like cards.

The known way out cuts a mesh into small groups of triangles, and makes coarser groups of them. Neighbours of different detail must meet without a gap, so the rims of groups are locked while they are made coarser, and other groups are formed on the next level so that rims do not stay forever. That needs a graph of dependencies between groups, leaves triangles standing along the rims, and a group still changes all at once.

## The idea

**The mesh has no levels. Each corner knows what becomes of it as it gets smaller in the picture.**

When a mesh is prepared, corners are pulled into neighbours one after the other, the least visible loss first, until little is left. `detail.rs` does this already. For each corner we keep where it went (its *parent*) and how much was lost, in metres (its *error*). Errors never fall along the way from a corner to its last parent.

A corner with the way to its parent is a *step*. While drawing, each step has an *allowance*: how many metres are less than half a pixel at the place of its corner. From that comes its *share*, from 0 to 1: it is 0 while the allowance is below half of the error, and 1 as soon as the allowance has reached the error. The place of a corner is then

```text
place(corner) = mix(position(corner), place(parent), share(corner))
```

The share belongs to the step, never to the corner that began the walk. So two corners that have met stay together. The place depends on the mesh and the camera, and on nothing else. Two things follow.

- **No gaps, by construction.** Whoever draws a corner, in whichever group, finds the same place for it. Rims need no lock, no stitch and no knowledge of the neighbour.
- **No jumps.** Shares change without a break, so places do too. There is no moment at which something is swapped. Textures and directions are mixed in the same way, with a parent for each corner where several are at one place.

### Fewer triangles

If a corner is pulled into another, triangles with both of them have no area left. What remains are always triangles of the original mesh with other corners. So each triangle has one number: the error at which it vanishes.

The triangles are divided into *cells*, and cells form a tree: a cell is all of its children together. Each cell has a list of those triangles that are left at its own error. The larger the cell, the higher its error and the shorter its list. Since cells hold original triangles, any cell may be next to any other one.

A cell can be drawn if all steps up to its error have a share of exactly 1. For that, a ball around the cell holds all corners that its own pass on the way there. The GPU goes down the tree until that is so. Every triangle that is not in the list has no area there, so leaving it out changes nothing. For culling, the ball holds the parents of the next steps too, because triangles reach there.

Each list has 128 triangles at most and names the corners that are already due, so that the walk begins close to its goal.

Rims become coarser like everything else, up to a handful of triangles for a whole rock.

### Small things have one allowance

A tree of 10 m at a distance of 60 m has nearly the same allowance everywhere. It gets a single one: the smallest. Then the steps that are done are exactly those that were made in advance. Only triangles that are on their way can turn over for a while. Only what is large compared to its distance, such as a cliff or the ground, has allowances that differ from corner to corner. Characters always have one, so bones do not disturb anything.

With different allowances, a step can be made although one it relied on was not, and a triangle can turn over. Bounds that hold each other, known from terrain since about 2001, make that rarer. They are not worth it: see below.

### Leaves

A crown cannot be pulled together like a rock: it is thousands of separate leaves. Pulled into itself, each one is gone at the same distance, and the tree is bare. So thin things become loose triangles, called *grains* (`grains.rs`).

- **Two become one.** When grains are too small for what is allowed, two that are close to each other join. The new one has the area of both, so the crown covers as much as before.
- **They slide.** What is allowed is divided into bands, each larger by √2 than the one before. For each band there is a *rung*, a list of grains with the places of their corners now and in the next band. The vertex shader mixes the two, so nothing is swapped.
- **Close by**, a plant is divided into pieces, and each has a band of its own. From 4 radii away on, the whole plant has one. Thick parts such as a trunk are drawn with cells as long as they are near.
- **Leaves cut out of a texture** first become smaller triangles without holes, which cover as much as what was there. Twigs that are closed tubes count once, not with both sides.
- **The size is checked.** While a model is made ready, each rung is drawn on the CPU from five sides and compared with all triangles. If it covers too much or too little, its grains shrink or grow.

Leaving leaves out and letting others grow is from Cook and others (2007). That they join in pairs and slide into each other is our addition.

Most plants of a forest have the same rungs, and an instance only says which one it needs. Nothing is placed for each plant in each frame. A material that moves corners, such as wind, moves grains as well.

A forest has no entities. `Scene::add_many` takes one page of plants in one call, `Scene::remove_many` takes it away, and `Scene::set_reach` lets a kind of plant shrink away before the distance at which its pages go. `Model::ready` does the slow part in another thread.

### Drawing

1. Cull instances, then cells, against the view and what hides them, see [below](#what-is-hidden).
2. Corners of the cells that are left are placed in a compute shader.
3. Triangles larger than a few pixels are drawn by the graphics card. Smaller ones are drawn by a compute shader, which is faster for them, and writes depth and the number of the triangle in one 64-bit word.
4. Each pixel is shaded once, whatever is behind it.

Without 64-bit atomics the graphics card draws everything. On Metal, wgpu asks for a recent family of graphics cards for them; which Macs are left out has to be checked. The M4 has them.

**Many of one kind.** For 100,000 trees, placing the corners of each one in each frame is too much. Trees of one kind at nearly the same distance have nearly the same shape. Shapes are kept for fixed allowances, each larger by a fifth than the one before, and an instance is a mix of the two beside it. That stays without jumps, and nothing is placed while nobody moves.

**Shadows** use the shape that the camera sees, or things would not fit their own shadows. See [below](#shadows).

### What is hidden

Things are drawn in two turns (`far.rs`).

1. Whatever the depth of the last picture does not hide is drawn.
2. From the depth that is there now, smaller versions are made, each with the farthest depth of four pixels. All that the first turn has left out is compared with them, and drawn if it is not hidden.

So an old picture only decides *when* something is drawn, and never *whether*. Nothing is missing when the camera jumps around a corner or when a wall falls: `tests/hidden.rs` compares each of these frames with one in which everything is drawn. The second turn is the pass `REST_PASS`. Terrain is drawn before it, so hills hide what is behind them.

This applies to whole plants and rocks and to each of their cells. Meshes that are not Regolith ones hide others, and are not left out themselves. `Scene::draw_hidden` turns it off, to measure it. Two turns with the depth of the last picture are known from Haar and Aaltonen (2015).

### Shadows

The sun has a map of depth with four square levels around the camera, 2048 texels wide (`shadow.rs`). They go 12, 54, 243 and 1094 m to each side. All things of the scene cast shadows but see-through ones, and all of them and the land receive them.

- **The same shaders.** A level is one more view for the shaders that choose cells and loose parts. Distances are still measured from the camera, so things have the shape that the picture shows. A surface may be off by a texel of the level, so far levels take coarse meshes.
- **Only what is needed.** What can throw no shadow into the picture is left out, with a margin for a camera that turns. If the camera leaves the margin, the level is drawn again at once. Otherwise the finest level is drawn when something has moved, and the others take turns, every second or fourth frame.
- **Edges stand still.** Levels move by whole texels, and an old level remembers from where it was drawn.

`SunShadow` turns them off. Lamps cast none yet, and the land does not cast any on things.

### Streaming

Meshes share one buffer on the GPU, the *pool* (`stream.rs`). `Scene::set_regolith_budget` says how large it may get, 256 MB if nobody asks for something else.

- **Tracks.** The data of a mesh is divided into tracks: the whole of its loose parts, the tree of its cells, and each piece close by (`pack.rs`). A track has stages from coarse to fine, and a stage needs nothing of a finer one. The first stage is always there, so there is never a hole.
- **One number is asked for.** While the shaders choose what to draw, they tell for each track the finest band that somebody needs. The CPU gets these numbers some frames later and has another thread read the stages from the kept file, the coarsest first.
- **One number answers.** Each track has a *floor*, a band that shaders do not go below. When a stage has arrived, the floor goes down slowly. All neighbours have the same one, so there are no gaps and no jumps.
- **Too much for the budget:** all tracks are asked for coarser by the same number of bands, until it fits. What was not needed for the longest time goes first.

There is no map of what is there and none of what is wanted, for groups or for places: only two numbers for each track. That is the difference to the patent of Microsoft below.

The trees of cells stay on the GPU as a whole, next to the pool. They are small.

## In the editor

- **LOD** of a shape gets one more choice beside those of today. A model with LODs of its own keeps them unless somebody asks for this.
- **View modes**, a menu in the corner of the scene, as Unreal has it with its Nanite views: triangles, cells, how coarse each place is, how often each pixel is drawn, what the compute shader drew, and corners that move at the moment.
- **Statistics** over the scene: cells and triangles tested, drawn and left out, memory, what is loading, and the time of each pass.
- For a selected model: triangles in the file and in the picture, size on the disk and in memory.

## What is old and what is ours

Corner trees with "the first parent that counts" are from 1997 (Hoppe; Luebke and Erikson) and on the GPU from 2009 (Hu, Sander and Hoppe). Bounds that hold each other are from terrain around 2001. Drawing with a buffer of numbers is from 2013 (Burns and Hunt). Leaving out leaves is from 2007.

What we have not found anywhere, in a search that was not complete: a tree of cells made of original triangles that needs neither locked rims nor a graph, because the place of a corner is a pure function; the same function for surfaces and for leaves; and shapes that many instances share. A paper of 2026 by Ladeuil and others also makes rims coarser, with progressive meshes in groups. We only know its summary and have to read it.

**Patents.** We looked on 2026-12-24. This is no legal advice, and a lawyer has to look before a release. No patent of Epic on such a system was found. Three that were read say what to stay away from:

| Patent | What it is about | Here |
|---|---|---|
| US 9,928,643 (Rogers) | A tree cut by planes, whose polygons across a plane are not made coarser | Nothing is locked |
| US 12,148,099 (Nvidia) | A grid over surfaces that decides how edges change | No grid; edges are chosen by their error |
| US 12,045,937 (Microsoft) | For each group, a map of the detail that is there and one of the detail that is wanted | Streaming must not be built like this |

Two filings of Nvidia about grouping triangles (DE 10 2025 155 275 and 155 394) have not been read yet.

## Measured

An experiment on the CPU of an Apple M4, 2026-12-24, with models of Poly Haven (CC0): a scanned boulder of 109,114 triangles and a cliff of 194,080. Half a pixel is allowed at 2560 × 1440. The program is not part of the engine; tests and benchmarks take its place when this is built.

| Seen from | Triangles needed | In the lists of the cells |
|---|---|---|
| Boulder of 1.5 m, 2.6 m away | 62,146 | 102,560 |
| 7 m | 18,214 | 26,415 |
| 30 m | 1,968 | 3,193 |
| 92 m | 284 | 511 |
| Cliff of 22 m, 18 m away | 71,026 | 105,323 |
| 40 m | 28,071 | 44,123 |
| 106 m | 7,512 | 11,611 |

- **Gaps:** in 144 cases, among them parts of a tree, no cell ever left out a triangle that still had an area.
- **Steps:** at most 1.7 for each corner in the mean, and never more than 10.
- **Turned over:** less than 0.2% of the area on both, but 1.9% of the cliff at 1.3 km, where 154 triangles are left. Bounds that hold each other help little and need up to 2.5 times the triangles, so they are left out.
- **Getting ready:** 0.5 s for the boulder and 1 s for the cliff, on one core.
- **A tree** (300,000 triangles each of the branches and the leaves of a jacaranda) shows what is missing. Twigs stay at 13,000 triangles at any distance and up to 14% of their area turns over. At 700 m all leaves are gone. The steps for leaves are needed for both.

### In the engine

`cargo bench -p ae-render --bench regolith` on an Apple M4, 2026-12-24: fields of the boulder at 2560 × 1440, milliseconds on the GPU, the middle of 40 frames. *Made* are the LODs of the engine, which allow 0.4 pixels.

| Rocks | All triangles | Made | Regolith | Triangles in files | Drawn | Off by |
|---|---|---|---|---|---|---|
| 1 | 0.28 | 0.39 | 0.63 | 0.1 million | 0.04 million | 0.50 pixels |
| 100 | 7.79 | 4.07 | 3.30 | 8.7 million | 0.78 million | 0.50 pixels |
| 1,024 | | 6.48 | 5.43 | 77.7 million | 1.26 million | 0.72 pixels |
| 10,000 | | 10.37 | 5.02 | 713.6 million | 1.20 million | 1.42 pixels |

Triangles in files are those of rocks in the view. With 1,024 and more, there is not enough room for half a pixel, so more is allowed. That bounds the time and the memory, which is 200 MB then. Tiny triangles and hidden rocks are what costs most.

**Jumps.** The camera goes away from a rock in 130 small steps, past the place where a level changes. The difference to all triangles changes by at most 1.5 of 255 from one picture to the next, the same all the time. With levels it is 0.6 most of the time and 5.7 at one moment. `tests/regolith.rs` checks it. The steady part is higher than with levels, because corners are always on their way: the light on them is a little off.

### Plants

`cargo bench -p ae-render --bench plants` on an Apple M4, 2026-12-25, at 2560 × 1440, milliseconds on the GPU. *Find* chooses what is drawn. The jacaranda of Poly Haven (CC0) has 3.86 million triangles, the fern 2,380. There are no shadows in these scenes.

| Plants | From | Find | Draw | Triangles in files | Drawn | Off by |
|---|---|---|---|---|---|---|
| 100 jacarandas | the ground | 0.79 | 12.75 | 178 million | 5.34 million | 1.07 pixels |
| 100 jacarandas | a hill | 0.24 | 9.66 | 352 million | 5.10 million | 0.89 pixels |
| 1,024 jacarandas | the ground | 0.91 | 12.15 | 1,399 million | 5.79 million | 1.18 pixels |
| 1,024 jacarandas | a hill | 0.24 | 10.00 | 2,933 million | 5.10 million | 0.90 pixels |
| 10,000 jacarandas | the ground | 0.79 | 12.44 | 12,499 million | 5.54 million | 1.23 pixels |
| 10,000 jacarandas | a hill | 0.28 | 10.74 | 26,506 million | 5.10 million | 0.86 pixels |
| 99,856 jacarandas | the ground | 1.21 | 14.69 | 121,614 million | 6.04 million | 1.20 pixels |
| 99,856 jacarandas | a hill | 0.78 | 13.65 | 257,942 million | 5.20 million | 0.90 pixels |
| 10,000 ferns | the ground | 0.22 | 4.46 | 8 million | 2.45 million | 0.50 pixels |
| 10,000 ferns | a hill | 0.18 | 6.29 | 16 million | 2.74 million | 0.50 pixels |
| 99,856 ferns | the ground | 0.42 | 5.92 | 75 million | 3.12 million | 0.50 pixels |
| 99,856 ferns | a hill | 0.47 | 8.41 | 159 million | 3.51 million | 0.50 pixels |

Triangles in files are those of plants in the view. Half a pixel was asked for, and the jacarandas had not enough room for it: 6 million grains are drawn at most.

**Hidden.** The same forests with everything drawn and with what is hidden left out, turn by turn in one run. In *houses*, two houses with a gap between them stand in front of the camera. *Rest* is the second turn.

| Jacarandas | From | Find | Draw | Rest | Off by |
|---|---|---|---|---|---|
| 100 | the ground, all | 1.00 | 12.58 | 0.32 | 1.04 pixels |
| | seen | 1.03 | 11.90 | 0.41 | 1.02 pixels |
| 10,000 | the ground, all | 0.95 | 12.61 | 0.32 | 1.23 pixels |
| | seen | 0.97 | 12.55 | 0.39 | 1.17 pixels |
| 100 | houses, all | 1.00 | 10.79 | 0.28 | 1.07 pixels |
| | seen | 0.88 | 5.92 | 0.34 | 0.50 pixels |
| 10,000 | houses, all | 0.94 | 10.52 | 0.27 | 1.23 pixels |
| | seen | 0.98 | 9.80 | 0.42 | 0.50 pixels |

It costs less than 0.1 ms more. In an open forest it does not help, as there are gaps between leaves everywhere. Behind houses, the room that becomes free makes everything else finer.

**Shadows.** `AE_BENCH_ONLY=shadows`: a walk through forests at 3 m/s while something else moves, so that levels are drawn all the time. *Shadows* is the mean of all frames, and in 95% of those with shadows to draw they took less than *Most*. *Picture* is the opaque pass with and without shadows on its surfaces.

| Plants | Sun | Shadows | Most | Picture |
|---|---|---|---|---|
| 100 ferns | high | 0.63 | 1.68 | 1.28, without 0.77 |
| 10,000 ferns | low | 1.06 | 1.21 | 3.16, without 2.43 |
| 99,856 ferns | low | 1.98 | 2.82 | 3.60, without 2.84 |
| 100 jacarandas | high | 2.35 | 3.43 | 12.48, without 10.85 |
| 1,024 jacarandas | low | 4.68 | 5.49 | 12.40, without 10.83 |
| 99,856 jacarandas | low | 4.65 | 5.23 | 12.49, without 10.80 |

If nothing but the camera moves, ferns need 0.02 ms, and jacarandas 3.4 to 4.1 ms, as their detail comes and goes all the time.

**Motion.** While the camera goes away from a jacaranda in steps of 1%, a pixel of it changes by 26.9 of 255 at most from one picture to the next, and by 24.9 with all triangles. No step stands out. `AE_BENCH_ONLY=walk` measures it.

**One jacaranda** at 1280 × 720, compared with all of its triangles in a picture with 16 times as many pixels:

| Metres | Covers | Bright | Triangles |
|---|---|---|---|
| 16 | 1.01 | 1.06 | 2,191,757 |
| 41 | 1.01 | 0.98 | 324,096 |
| 81 | 1.02 | 0.99 | 215,989 |
| 135 | 1.00 | 0.99 | 52,567 |
| 271 | 0.98 | 1.02 | 10,833 |
| 542 | 1.07 | 1.07 | 1,064 |

At 542 m, where the tree is 40 pixels high, its trunk falls apart into single pixels. In wind, a fern at 10 m bends a fifth less than with all triangles. A field of ferns covers 1.09 times as much as it should at 30 m, and 1.41 times at 90 m, where each is one pixel.

**Memory.** All of the jacaranda has 456 MB. With streaming and the budget of 256 MB, a flight from 162 m to 16 m in two seconds (`AE_BENCH_ONLY=fly`, 1280 × 720, Apple M4) goes like this:

| Metres | MB on the GPU | MB still to load | Coarser |
|---|---|---|---|
| 162 | 2 | 0 | 1.0 |
| 69 | 15 | 0 | 1.0 |
| 51 | 34 | 23 | 1.0 |
| 29 | 69 | 7 | 1.0 |
| 16 | 217 | 0 | 1.4 |

Everything is there 0.4 s after the camera has stopped, and no picture changes more than the flight itself makes it change. With a budget of 64 MB it stays at 57 MB and is 4 times coarser at the end. Forests of 100 to 99,856 jacarandas need 177 to 195 MB at 2560 × 1440. The kept file has 478 MB, and making it takes 22 s.

**The light.** Pulling corners together only by distance made bumps vanish from the light long before they vanished from the outline. So how much the direction of the surface turns counts as an error as well.

### Tiny triangles

`cargo bench -p ae-render --bench tiny` on an Apple M4, 2026-12-25, 2560 × 1440. Both ways find the nearest triangle for each pixel, and find the same one. The compute way only uses numbers of 32 bits, which all graphics cards have. Milliseconds:

| Triangles | Legs | Card | Compute | Its first round alone |
|---|---|---|---|---|
| 1 million | 1 pixel | 1.13 | 1.62 | 1.13 |
| 4 million | 0.7 pixels | 2.89 | 3.88 | 2.24 |
| 4 million | 1 pixel | 3.33 | 4.27 | 2.42 |
| 4 million | 2 pixels | 4.11 | 5.45 | 3.09 |
| 4 million | 4 pixels | 4.19 | 8.46 | 5.01 |

So the graphics card draws them itself. Cards of other brands may differ and were not measured. A forest needs 11 ms for 5.5 million triangles, which is far more than finding the nearest ones takes here. The rest is work for corners and for pixels that are drawn over, so shading once per pixel may save more.

## Stages

1. **Rocks and buildings.** Built. Getting models ready and keeping that on the disk, the tree of cells and the walk on the GPU, drawn by the graphics card. View modes and statistics.
2. **Hidden things and shadows.** Built. A compute shader for tiny triangles does not pay off on the Apple M4, see [below](#tiny-triangles). Shading once per pixel is still open.
3. **Trees.** Built: leaves and twigs that join, leaves with holes, wind, and forests of 100,000 trees. Left: trunks far away, wind on far plants, and a smaller file.
4. **Worlds larger than memory.** Built: streaming. Left: compressed cells, and land made in pieces that fit.
5. **Everything else.** Characters, shadows, and materials from the material graph.

## Open questions

- What should the light on a surface count for? It is a number chosen by eye and by the test pictures.
- How many triangles does pulling corners into corners need, compared with free places?
