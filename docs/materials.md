# The material graph: the plan

All six stages are built (2026-12-25); see [the manual](manual/materials.md). The goal is that whatever a surface can look like can be made from nodes, as in Unreal and in Unity's Shader Graph, and that new nodes can be added. Texture bombing, parallax, a sword that glows and brushes that paint the ground are examples, not the limit. Everything is our own design; code of other engines is not a source.

It is not a language for the rules of a game. Those stay in Rust.

## What decides the design

- **Kinds and materials.** A graph is a *kind* of material and becomes one shader. A *material* is a kind with its own numbers, colours and textures. A thousand materials of one kind are drawn together and need no other shader, so a game should have few kinds and may have many materials.
- **The GPU goes on deciding what is drawn.** Today one draw call with prepared draws covers the whole scene. With kinds there is one for each kind in use, and the CPU does nothing for each object.
- **Nobody waits for a shader.** A new one is made beside the game. Until it is ready, the last one that worked is drawn, or plain grey.
- **A mistake is shown where it is.** A graph is checked before it becomes a shader, and the message names the node.
- **What is not used costs nothing.** Only nodes that lead to the output get into the shader, and work that does not depend on the pixel is done once.

## From graph to picture

1. **The file** (`.amaterial`, JSON) has nodes with settings, links, and the parameters that a material may change. A material that only changes parameters is a small file with the same ending, which names the other one.
2. **Check.** Types are numbers with one to four parts, and textures. One number fits everywhere; everything else has to agree. Circles are refused.
3. **Order and share.** Equal nodes with equal inputs become one, constants are worked out, and what does not reach the output falls away.
4. **WGSL.** Each node writes a line or calls a function. The result is one function, `surface`, between the engine's own vertex and light code. So light, lamps, shade and fog are the same for all kinds, and a change of them reaches every graph.
5. **Validation** by `naga`, which wgpu brings along, before a device sees it.

`surface` gets the place, the direction to the eye, normal, texture coordinates, time, and what the instance brings. It returns colour, roughness, metal, normal, light of its own, and opacity. A second function may move corners.

**Textures** stay in the one table, so kinds do not need groups of their own. **Tangents** for normal maps are worked out from the picture, so meshes do not have to carry them.

**Graphs inside of graphs** are put in the place of their nodes before anything else (`flat.rs`), so there is one graph again. A step that two layers share is done once, and what nobody asks for falls away. Its own values become pins of the node; textures stay something that the finished material can set, by a name such as `bricks: Colour`. A mistake inside names the outer node, the file and the inner node.

**Paint** is kept in blocks of 4 × 4 × 4 cells along the axes of the thing, and only where its surface is (`paint.rs`). An index says where each block begins. All of it lies among the words of a material that nothing is drawn with, so it needs no texture and no coordinates on the mesh, and a stroke sends only the blocks that it has changed. The shader mixes the eight cells around a place.

**Land** is drawn by its own gem, with the `surface` of the kind that its material has. It binds the words and textures of the scene, and gives the weights of its layers along. Its pipeline is made beside the game, like all others.

**Own WGSL** is read by `naga` once to find the pins and mistakes, with their lines. The names in a file get a number in front, so files do not get in each other's way. A file cannot bind anything or have entry points, so it sees only what other nodes see.

## How it is drawn

- Draws are sorted by kind, and one indirect call draws each kind. Culling still finds the parts of a mesh one after the other, and a list says which draw each belongs to.
- A material has 48 bytes and a place in a buffer with the values of its kind. The plain material stays a kind without a graph and is as fast as before.
- **Regolith** sorts its triangles by kind on the GPU, because one cell can have several.
- Order in a frame: solid, then with holes, then land, water, sky and clouds, then see-through, then sparks.
- **See-through surfaces need no order.** The GPU draws all of a kind at once, so nothing could sort them, and sorting whole objects would jump where they cross. Instead, they are drawn three times. First: how near the nearest one is in each pixel, and how far the farthest. Second: how much light they take away, summed up at four depths between those two, and how they colour, bend and blur what is behind them. Third: their own light, less by what the sum says is in front of them. Sums and products do not depend on an order. Two surfaces are exact, and more of them if they are not close to each other within the same quarter. The idea to add up lost light in slices goes back to the opacity shadow maps of Kim and Neumann (2001); what is ours is to use it from the eye, between the ends of each pixel, and to take a surface's own share out of the sum.

**Mirrors** (`surroundings.rs`). The atmosphere draws the sky into one square picture, which has the whole sphere in it, with smaller versions for rough surfaces. It is only made again when the sky changes. Each surface takes from it what its shine would, by curves that we fitted to the sum over all directions, so it needs no table. This is plain arithmetic and gives the same picture on every GPU.

**What is near** (`march.wgsl`) is followed through the finished picture, for kinds that ask for it. They are drawn a second time at the same depth, and add the difference between what the ray meets and the sky that was there. A ray counts only where it goes from before a thing to behind it, and the place is worked out between the pixels. Where it passes behind an edge, it fades to the sky, as nobody knows how thick a thing is.

**Decals** are the far sides of boxes, drawn after everything solid, with the place taken from the depth. All of a kind are one indirect call.

**Steady shine.** Where the normal bends much within a pixel, a surface is made as much rougher. Without that, rims and bumps far away sparkle in motion.

## Stages

Each one ends with something to try in the editor, a benchmark, and a look at it in motion.

1. **Kinds.** Files, check, WGSL, several pipelines in the scene, parameters, and materials in scenes. Nodes for numbers, textures, noise, time and place.
2. **The editor.** The panel "Material" with graph, preview on a ball, a cube or a model of the project, fields of parameters, and undo.
3. **More than colour.** Normal maps, parallax, holes, light of its own, moved corners such as wind, textures that do not repeat visibly, and places on the thing itself, so that patterns go along with what moves.
4. **See-through.** Glass, holograms, flames on a sword, soft edges where something touches another, and work with Astra VFX.
5. **Parts to reuse.** Graphs inside of graphs, a node with own WGSL, layers of materials, and nodes from gems.
6. **Painting.** Brushes that put materials on the ground and on models, and materials for land.

## Targets

On an Apple M4 at 2560 × 1440, with a benchmark for each:

- The scene of `cargo bench -p ae-render` with the plain material is as fast as before kinds.
- 10,000 objects with 1,000 materials of 16 kinds take at most 0.1 ms more on the CPU than with one.
- A change in the editor is seen within 100 ms. Another number is, in 0.5 ms; another node takes 150 ms, while the old picture goes on (`cargo bench -p ae-gem-material-client --bench change`).

What stages 3 to 6 cost, measured there with `cargo bench -p ae-gem-material-client --bench surfaces`:

| | GPU, ms |
|---|---|
| 10,000 ferns, solid | 7.3 |
| the same with holes | 9.7 |
| the same in the wind | 10.0 |
| A wall that fills the picture, with a colour | 0.24 |
| the same with bumps and depth | 1.08 |
| 10,000 boxes of glass, one behind the other | 3.9 |
| A wall of glass that fills the picture | 1.5 |
| A wall of cobbles without repeats, with scattered leaves | 2.0 |
| the same with puddles and rings of rain over it, as two layers | 4.3 |
| Cobbles, moss, snow, water and embers for paint, without paint | 6.1 |
| the same, painted all over | 7.2 |

What a surface can have besides, on a wall that fills the picture:

| | GPU, ms |
|---|---|
| One colour | 0.37 |
| the same under the sky of the atmosphere | 0.38 |
| with varnish | 0.48 |
| with fuzz | 0.38 |
| with scratches | 0.53 |
| with light inside | 0.35 |
| with all four | 0.75 |
| that mirrors what is near, facing the camera, so that rays end at once | 2.7 |
| with a floor before it, where rays are followed | 5.0 |
| with 10,000 decals, about ten on top of each other | 8.8 |

Glow takes about 0.5 ms for the whole picture. Boxes of glass one behind the other take 3.9 ms since they have haze and tint what is between them; it was 3.3 before.

Land at 1,000 m/s takes 1.4 ms in plain colours and 3.5 ms with `land.amaterial` (`cargo bench -p ae-gem-terrain-client --bench flight -- passes material`). Most of it is its noise: each layer of *Noise* that is seen costs about 0.25 ms on a full picture, so a texture is the better choice where one will do. All layers of a material are worked out, also where only one is seen.

What brushes cost the CPU with cells of 5 cm (`cargo bench -p ae-gem-material-client --bench paint`): a touch of 0.5 m takes 0.01 ms, and one of 3 m 0.3 ms. 1,000 things that are touched in every picture take 1.2 ms together, and 10,000 take 14 ms. A square of ground of 6 MB is saved in 23 ms, as 0.25 MB.

Most of the ferns' time is their triangles, not their material: leaves lose few triangles with the distance. That is for the stage of Regolith that takes on plants.
