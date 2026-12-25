---
title: "ae-gem-material-client"
description: "Materials that are made of nodes: graphs, and the shaders that they become."
source: "gems/material/client"
generated: true
---

# ae-gem-material-client

Materials that are made of nodes.

A [`Graph`](graph.md) is a kind of material: [`compile`](index.md#compile) checks it and writes one shader for it. Its
[parameters](parameter.md) are what the materials of that kind can set for themselves without
another shader. [`NODES`](index.md#nodes) has all kinds of nodes.

```rust
use ae_gem_material_client::{Graph, Value, compile};

let mut graph = Graph::default();
let glow = graph.add("own-color");
graph.set(glow, "name", Value::Text("Glow".into()));
let rim = graph.add("rim");
let both = graph.add("multiply");
let surface = graph.add("surface");
graph.link((glow, "out"), (both, "a"));
graph.link((rim, "out"), (both, "b"));
graph.link((both, "out"), (surface, "light"));
let shader = compile(&graph).unwrap();
assert_eq!(shader.parameters[0].name, "Glow");
```

## In a game

[`MaterialGem`](materialgem.md) reads the files of a project. A file has a graph, or it is a [`Look`](look.md): the name
of another file, and values for its parameters. An entity gets one with [`Wears`](wears.md), and
[`Painted`](painted.md) lets scripts choose others and change values. Things with the same file have the
same material, so they are drawn together. A thing whose values a script changes gets one for
itself, without another shader.

Every eighth picture, one of the files in use is looked at, and read again if it has changed.
`cargo bench -p ae-gem-material-client` measures what thousands of changes cost.

## Network

Nothing here is sent. Materials are only looks, and a server does not know them.

## Structs

| Name | What it is |
|---|---|
| [`Brush`](brush.md) | How paint is put on. |
| [`Compiled`](compiled.md) | What a graph becomes. |
| [`End`](end.md) | One end of a [`Link`](link.md): a node, and the key of its input or output. |
| [`Form`](form.md) | How a node looks from outside. |
| [`Glow`](glow.md) | Bright things have a soft glow, as in a camera, while something with this is in the world. |
| [`Graph`](graph.md) | What a material is made of: nodes, and links between them. |
| [`Group`](group.md) | Nodes in a frame with a name. |
| [`Input`](input.md) | Something that goes into a node. |
| [`Layer`](layer.md) | Something that a brush can put on a thing or on land, as a material calls it. |
| [`Library`](library.md) | Files that graphs use: other graphs, and WGSL. |
| [`Link`](link.md) | Brings what a node gives to an input of another one. |
| [`Look`](look.md) | A material that is another one with other values. |
| [`MaterialGem`](materialgem.md) | Gives things in scenes the materials of files, with the part "Material" ([`Wears`](wears.md)). |
| [`Materials`](materials.md) | The materials of the project that are in use, by their paths in it, such as `materials/lava.amaterial`. |
| [`Mistake`](mistake.md) | Why a graph cannot be drawn. |
| [`Node`](node.md) | One step of a [`Graph`](graph.md). |
| [`NodeKind`](nodekind.md) | A kind of node. |
| [`Note`](note.md) | A text beside the nodes. |
| [`Output`](output.md) | Something that comes out of a node. |
| [`OwnValues`](ownvalues.md) | Values that an entity has for itself, by the names of parameters. |
| [`Paint`](paint.md) | Paint on an entity with a [`MeshInstance`](../ae-render/meshinstance.md). |
| [`PaintFile`](paintfile.md) | Paint from a file, with the part "Paint" of a scene. |
| [`Parameter`](parameter.md) | Something that each material of a kind can set. |
| [`Port`](port.md) | An input or an output of a [`Form`](form.md). |
| [`Wears`](wears.md) | The materials of an entity with a [`MeshInstance`](../ae-render/meshinstance.md), in place of those of its mesh. |

## Enums

| Name | What it is |
|---|---|
| [`Contents`](contents.md) | What a file `.amaterial` has in it. |
| [`Corner`](corner.md) | How a node works where corners are moved. |
| [`Holds`](holds.md) | What goes through a port. |
| [`Preset`](preset.md) | What a [`Parameter`](parameter.md) is. |
| [`Quality`](quality.md) | How much the materials of a game may cost. |
| [`Role`](role.md) | What a node is to the compiler. |
| [`Unlinked`](unlinked.md) | What an input has without a link. |
| [`Value`](value.md) | A value in a file. |

## Traits

| Name | What it is |
|---|---|
| [`Painted`](painted.md) | Materials for [`Me`](../ae-script/me.md). |
| [`Paints`](paints.md) | Brushes for [`Me`](../ae-script/me.md). |

## Functions

### compile

```rust
fn compile(graph: &Graph) -> Result<Compiled, Mistake>
```

Checks a graph and writes its shader. One that uses other files needs [`Library::compile`](library.md#compile).

#### Errors

Tells the first mistake that keeps it from being drawn.

**Parameters**

- `graph`: [`&Graph`](graph.md)

**Returns** [`Result<Compiled, Mistake>`](compiled.md)

### node_kind

```rust
fn node_kind(key: &str) -> Option<&'static NodeKind<'static>>
```

The kind with this key.

**Parameters**

- `key`: `&str`

**Returns** [`Option<&'static NodeKind<'static>>`](nodekind.md)

### paint

```rust
fn paint(world: &mut World, entity: Entity, at: Position, brush: &Brush) -> bool
```

Paints an entity with a [`MeshInstance`](../ae-render/meshinstance.md) at a place in the world. One without [`Paint`](paint.md) gets
some. Its material has to have the node "Paint" for anybody to see it. Returns whether anything
is different now.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`
- `at`: [`Position`](../ae-world/position.md)
- `brush`: [`&Brush`](brush.md)

**Returns** `bool`

## Constants

### GLOW

```rust
const GLOW: &str = "glow";
```

The key of the part of a scene that lets bright things glow.

### MATERIAL

```rust
const MATERIAL: &str = "material";
```

The key of the part for materials.

### NODES

```rust
const NODES: &[NodeKind<'static>] = _;
```

All kinds, in the order of the menu.

### PAINT

```rust
const PAINT: &str = "paint";
```

The key of the part for paint.

### REACH

```rust
const REACH: f32 = 0.5;
```

How far corners move at most if the graph does not tell, in metres.
