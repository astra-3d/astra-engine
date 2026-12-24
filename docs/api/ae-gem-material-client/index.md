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

## Network

Nothing here is sent. Materials are only looks, and a server does not know them.

## Structs

| Name | What it is |
|---|---|
| [`Compiled`](compiled.md) | What a graph becomes. |
| [`End`](end.md) | One end of a [`Link`](link.md): a node, and the key of its input or output. |
| [`Graph`](graph.md) | What a material is made of: nodes, and links between them. |
| [`Input`](input.md) | Something that goes into a node. |
| [`Link`](link.md) | Brings what a node gives to an input of another one. |
| [`Mistake`](mistake.md) | Why a graph cannot be drawn. |
| [`Node`](node.md) | One step of a [`Graph`](graph.md). |
| [`NodeKind`](nodekind.md) | A kind of node. |
| [`Output`](output.md) | Something that comes out of a node. |
| [`Parameter`](parameter.md) | Something that each material of a kind can set. |

## Enums

| Name | What it is |
|---|---|
| [`Default`](default.md) | What a [`Parameter`](parameter.md) is. |
| [`Holds`](holds.md) | What goes through a port. |
| [`Role`](role.md) | What a node is to the compiler. |
| [`Unlinked`](unlinked.md) | What an input has without a link. |
| [`Value`](value.md) | A value in a file. |

## Functions

### compile

```rust
fn compile(graph: &Graph) -> Result<Compiled, Mistake>
```

Checks a graph and writes its shader.

#### Errors

Tells the first mistake that keeps it from being drawn.

**Parameters**

- `graph`: [`&Graph`](graph.md)

**Returns** [`Result<Compiled, Mistake>`](compiled.md)

### node_kind

```rust
fn node_kind(key: &str) -> Option<&'static NodeKind>
```

The kind with this key.

**Parameters**

- `key`: `&str`

**Returns** [`Option<&'static NodeKind>`](nodekind.md)

## Constants

### FRAME_WGSL

```rust
const FRAME_WGSL: &str = "// What a graph gets for each pixel.\nstruct Pixel {\n    // Where it is in the world, in metres.\n    world: vec3f,\n    // Towards the camera, with a length of 1, and how far away it is in metres.\n    eye: vec3f,\n    far: f32,\n    normal: vec3f,\n    uv: vec2f,\n    // In seconds.\n    time: f32,\n    material: u32,\n}\n// What it gives.\nstruct Surface {\n    color: vec3f,\n    roughness: f32,\n    metallic: f32,\n    normal: vec3f,\n    light: vec3f,\n    opacity: f32,\n}\n// The renderer has the real ones. These are only to check a graph without a renderer.\nfn own_number(material: u32, word: u32) -> f32 { return f32(material + word); }\nfn own_color(material: u32, word: u32) -> vec3f { return vec3f(f32(material + word)); }\nfn own_texture(material: u32, word: u32) -> u32 { return material + word; }\nfn look_up(texture: u32, uv: vec2f) -> vec4f { return vec4f(uv, f32(texture), 1.0); }\n";
```

What the renderer gives to `surface`, and what it gets.

### NODES

```rust
const NODES: &[NodeKind] = _;
```

All kinds, in the order of the menu.
