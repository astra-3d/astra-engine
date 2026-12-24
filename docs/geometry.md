# Geometry without levels: the plan

Working name: **Continuum**. No part of it is in the engine yet; the main idea was tried on real models, see [Measured](#measured). The goal is an open world of film assets, with trees of 200,000 triangles and scanned rocks, in which nobody ever sees a change of detail. It is to rival Nanite and is not a copy of it: papers and patents are the sources, code of other engines is not.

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

A crown cannot be pulled together like a rock: it is thousands of separate leaves. Pulled into itself, each one is gone at the same distance, and the tree is bare. So the last step of a leaf leads to another leaf close by on the same branch. It slides into it, and that one grows by its area, so that the crown covers as much as before. This is the same step as for any other corner, with a growth beside the error. Leaving leaves out and letting others grow is from Cook and others (2007); that they slide into each other is our addition. Thin twigs need the same.

When even the leaves that are left are below a pixel, a tree becomes a cloud of coloured points that know which way their leaves faced: the last leaves are these points. They hang on the same bones as the branches, so that forests sway far away too.

### Drawing

1. Cull instances, then cells, against the view and the depth of the last frame.
2. Corners of the cells that are left are placed in a compute shader.
3. Triangles larger than a few pixels are drawn by the graphics card. Smaller ones are drawn by a compute shader, which is faster for them, and writes depth and the number of the triangle in one 64-bit word.
4. Each pixel is shaded once, whatever is behind it.

Without 64-bit atomics the graphics card draws everything. On Metal, wgpu asks for a recent family of graphics cards for them; which Macs are left out has to be checked. The M4 has them.

**Many of one kind.** For 100,000 trees, placing the corners of each one in each frame is too much. Trees of one kind at nearly the same distance have nearly the same shape. Shapes are kept for fixed allowances, each larger by a fifth than the one before, and an instance is a mix of the two beside it. That stays without jumps, and nothing is placed while nobody moves.

**Shadows** use the shape that the camera sees, or things would not fit their own shadows.

**Streaming.** Coarse cells are loaded first, with all parents they need. Where fine ones are missing, the steps are held at 1, for all neighbours alike.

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

Not measured yet: how it looks, the time on the GPU, and how many triangles other ways would need.

## Stages

1. **Rocks and buildings.** Getting models ready and keeping that on the disk, the tree of cells and the walk on the GPU, drawn by the graphics card. View modes and statistics.
2. **Tiny triangles.** The compute shader for them, shading once per pixel, and leaving out what is hidden.
3. **Trees.** Steps for leaves and twigs, points, wind, shapes shared by many. A forest of 100,000 trees.
4. **Worlds larger than memory.** Streaming, compressed cells, and land made in pieces that fit.
5. **Everything else.** Characters, shadows, and materials from the material graph.

## Open questions

- The error is a mean. A thin spike can go too early, so the largest distance has to be kept as well.
- How does it look in motion, compared with all triangles?
- Do leaves that slide into each other shimmer?
- How many triangles does pulling corners into corners need, compared with free places?
