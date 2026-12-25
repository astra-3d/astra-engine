---
title: "ae-render"
description: "The renderer of Astra Engine: GPU device, render graph and scene."
source: "crates/ae-render"
generated: true
---

# ae-render

In games it is `astra_engine_client::render`.

The renderer.

## Owns

The GPU device, the render graph, the scene of meshes that the GPU culls and draws, and the
light of the sun and of lamps.

## Does not own

Windows, which are `ae-platform`'s, and effects such as water or fog, which are gems
that add passes to the graph.

## Structs

| Name | What it is |
|---|---|
| [`Bone`](bone.md) | A bone of a model, seen from its shape. |
| [`Extras`](extras.md) | What a surface can have besides colour, roughness and metal. |
| [`Frame`](frame.md) | A picture to draw into, to be handed back with [`Frame::present`](frame.md#present). |
| [`Gpu`](gpu.md) | The GPU instance, adapter, device and queue. |
| [`Grounds`](grounds.md) | Ground that is not made of meshes, such as terrain. |
| [`Hit`](hit.md) | An entity that a ray meets. |
| [`Image`](image.md) | A picture for a surface, row by row from the top. |
| [`InstanceId`](instanceid.md) | An instance of a [`Scene`](scene.md). |
| [`Instances`](instances.md) | Which entity is which instance, and what has disappeared since the last frame. |
| [`Kind`](kind.md) | How everything of one kind of material gets its look. |
| [`KindId`](kindid.md) | A kind of material of a [`Scene`](scene.md). |
| [`Kinds`](kinds.md) | The pipelines of all kinds. |
| [`LocalLights`](locallights.md) | The lamps of a frame on the GPU, for passes that shade something. |
| [`Look`](look.md) | How the light of the scene becomes a picture. |
| [`ManyId`](manyid.md) | Instances that were added together, see [`Scene::add_many`](scene.md#add_many). |
| [`Material`](material.md) | How a surface looks. |
| [`MaterialId`](materialid.md) | A material of a [`Scene`](scene.md). |
| [`Mesh`](mesh.md) | A shape made of triangles. |
| [`MeshId`](meshid.md) | A mesh of a [`Scene`](scene.md). |
| [`MeshInstance`](meshinstance.md) | Draws a mesh at the entity's [`Transform`](../ae-world/transform.md). |
| [`Model`](model.md) | A shape with its materials and textures, not yet part of a [`Scene`](scene.md). |
| [`Pass`](pass.md) | A step of a frame. |
| [`PassContext`](passcontext.md) | What a running pass has at hand. |
| [`Picker`](picker.md) | Finds what is under the pointer, in the places where the last frame showed it. |
| [`Picture`](picture.md) | A finished picture, four bytes per pixel, row by row from the top left. |
| [`Posed`](posed.md) | Where the bones of an entity are in [`SceneBuffers::poses`](scenebuffers.md#poses), for an entity whose mesh has a [`Rig`](rig.md). |
| [`Primitive`](primitive.md) | The part of a mesh that has one material. |
| [`Rays`](rays.md) | The directions in which the pixels of a picture look, for passes that cover the screen. |
| [`RegolithStats`](regolithstats.md) | What was drawn of Regolith meshes in one of the last frames. |
| [`RenderGraph`](rendergraph.md) | The passes of a frame. |
| [`RenderStartup`](renderstartup.md) | Runs once, when [`Gpu`](gpu.md) and [`RenderGraph`](rendergraph.md) have just been created and before the first frame is drawn. |
| [`Rig`](rig.md) | The bones of a model that can move. |
| [`Scene`](scene.md) | Everything there is to draw. |
| [`SceneBuffers`](scenebuffers.md) | The GPU's copy of a [`Scene`](scene.md), and the lists that culling writes. |
| [`SceneGem`](scenegem.md) | Draws entities that have a [`MeshInstance`](meshinstance.md), seen by the entity with a [`Camera`](../ae-look/camera.md), in the light of the [`Sun`](../ae-look/sun.md) and of all entities with a [`PointLight`](../ae-look/pointlight.md) or a [`SpotLight`](../ae-look/spotlight.md). |
| [`SceneStartup`](scenestartup.md) | The part of [`RenderStartup`](renderstartup.md) that adds the passes and the depth texture of the scene. |
| [`SceneTime`](scenetime.md) | How long the scene has been shown, which materials that move go by. |
| [`Screen`](screen.md) | What the next frame is drawn on. |
| [`ShadeArea`](shadearea.md) | The part of the world that a [`SunShade`](sunshade.md) is for. |
| [`ShadeUniform`](shadeuniform.md) | `Shade` in `shade.wgsl`. |
| [`Skin`](skin.md) | How a corner hangs on bones: up to four of them, and how much each counts, in parts of 255. |
| [`SunShade`](sunshade.md) | How much sunlight gets to places under something that floats. |
| [`SunShadow`](sunshadow.md) | The shadows of the sun. |
| [`Surroundings`](surroundings.md) | The sky and the haze, as pictures for the GPU. |
| [`TargetId`](targetid.md) | A texture as the graph sees it, before one is created. |
| [`TextureDescription`](texturedescription.md) | A texture that lives for one frame, at the size of the screen. |
| [`TextureId`](textureid.md) | A texture of a [`Scene`](scene.md). |
| [`Unfinished`](unfinished.md) | Who still loads something for the picture. |
| [`Veils`](veils.md) | What see-through surfaces are drawn with. |
| [`Vertex`](vertex.md) | A corner of a triangle. |
| [`View`](view.md) | What a camera sees. |
| [`WaitsForKinds`](waitsforkinds.md) | While this is there, each frame waits until the shaders of all kinds of materials are ready, and until all detail of [`Detail::Regolith`](detail.md#regolith) meshes is there that earlier frames have asked for. |
| [`Wgsl`](wgsl.md) | A piece of WGSL. |
| [`WindowSurface`](windowsurface.md) | The chain of pictures that a window shows. |

## Enums

| Name | What it is |
|---|---|
| [`Detail`](detail.md) | Which versions with fewer triangles (LODs) a [`Model`](model.md) is drawn with when it is small in the picture. |
| [`Edges`](edges.md) | How the stairs of edges are smoothed. |
| [`GpuError`](gpuerror.md) | Why there is no GPU to draw with. |
| [`GraphError`](grapherror.md) | Why the passes cannot be put in order. |
| [`ImageError`](imageerror.md) | Why an image was refused. |
| [`ImageKind`](imagekind.md) | What the numbers in an image mean. |
| [`MeshError`](mesherror.md) | Why a mesh was refused. |
| [`ModelError`](modelerror.md) | Why a model could not be used. |
| [`RenderSet`](renderset.md) | The stages of [`Render`](../ae-app/render.md). |
| [`Shows`](shows.md) | What the picture shows. |
| [`Tone`](tone.md) | What happens to light that is too bright for a screen. |

## Macros

### wgsl

Includes a WGSL file as a [`Wgsl`](wgsl.md). The path is relative to the Rust file.

```rust
/// How grass bends in the wind.
pub const WIND: Wgsl = wgsl!("wind.wgsl");

let module = gpu.shader("grass", &[SCENE_WGSL, WIND, wgsl!("grass.wgsl")]);
```

## Functions

### configure

```rust
fn configure(app: &mut App)
```

Sets up the render schedules of an application. The gem that provides the screen does
this once.

**Parameters**

- `app`: [`&mut App`](../ae-app/app.md)

## Constants

### COLOR_FORMAT

```rust
const COLOR_FORMAT: TextureFormat = wgpu::TextureFormat::Rgba16Float;
```

The format of the [`COLOR_TEXTURE`](index.md#color_texture). Light can be much brighter than 1 in it.

### COLOR_TEXTURE

```rust
const COLOR_TEXTURE: &str = "color";
```

The name of the texture with the light of the scene, before exposure and tone mapping. The
opaque pass clears it, and alpha is 0 where nothing is drawn. Everything that belongs to
the scene is drawn into it, and not to the screen.

### CULL_PASS

```rust
const CULL_PASS: &str = "cull";
```

The name of the pass before all others that draw, in which the GPU finds what is visible.
It also chooses the [`LocalLights`](locallights.md).

### DECAL_PASS

```rust
const DECAL_PASS: &str = "decals";
```

The name of the pass that draws what lies on solid things, such as stains. All that is solid is
drawn before it, and the sky and the haze after it.

### DEPTH_TEXTURE

```rust
const DEPTH_TEXTURE: &str = "depth";
```

The name of the depth texture. It holds 1 close by and 0 at infinity, and the opaque
pass clears it. A pass that draws more solid surfaces runs after that one and loads it.

### KIND_WGSL

```rust
const KIND_WGSL: Wgsl = _;
```

The functions that the WGSL of a [`Kind`](kind.md) can call for its words and textures, for passes that
draw such a kind themselves. Those have to name what
[`SceneBuffers::material_layout`](scenebuffers.md#material_layout) and [`SceneBuffers::draw_layouts`](scenebuffers.md#draw_layouts) bind as this expects it.

### LIGHT_WGSL

```rust
const LIGHT_WGSL: Wgsl = _;
```

How surfaces look in the light of the sun: the function `reflect_sun`. `reflect_lamp` is the
same for many lamps.

### LIGHTS_WGSL

```rust
const LIGHTS_WGSL: Wgsl = _;
```

Finding the lamps at a place, and how a surface looks in their light: `reflect_lights`,
`lights_at`, `next_light` and `light_here`. It needs [`LIGHT_WGSL`](index.md#light_wgsl), and
the group [`LocalLights::GROUP`](locallights.md#group) in the layout of the pipeline.

### MAX_KINDS

```rust
const MAX_KINDS: usize = 256;
```

How many kinds a scene can have, with the plain one.

### NO_LIGHTS_WGSL

```rust
const NO_LIGHTS_WGSL: Wgsl = _;
```

The same functions as in [`LIGHTS_WGSL`](index.md#lights_wgsl) for a world without lamps. It has no bindings.

### OPAQUE_PASS

```rust
const OPAQUE_PASS: &str = "opaque";
```

The name of the pass that draws solid surfaces.

### REGOLITH_PASS

```rust
const REGOLITH_PASS: &str = "regolith";
```

The name of the pass that chooses the cells of Regolith meshes and puts their corners in
place.

### REST_PASS

```rust
const REST_PASS: &str = "opaque rest";
```

The name of the pass that draws what is left of the solid surfaces: that of
[`Detail::Regolith`](detail.md#regolith) meshes which was hidden in the last picture and is
not any more. A gem that draws the ground or other large things runs between
[`OPAQUE_PASS`](index.md#opaque_pass) and this one, so that nothing is done for what they hide.

### SCENE_WGSL

```rust
const SCENE_WGSL: Wgsl = _;
```

The structs `View` and `Instance`, and how to place a point of an instance, for shaders
that draw the scene. It needs [`SHADE_WGSL`](index.md#shade_wgsl).

### SEE_THROUGH_PASS

```rust
const SEE_THROUGH_PASS: &str = "see-through";
```

The name of the pass that draws see-through surfaces. What belongs behind them, such as the sky,
runs before it.

### SHADE_WGSL

```rust
const SHADE_WGSL: Wgsl = _;
```

The struct `Shade`, and `sun_reaches`, which reads the map.

### SHADOW_PASS

```rust
const SHADOW_PASS: &str = "shadow";
```

The name of the pass that draws the [`SunShadow`](sunshadow.md). What gives entities a pose runs before it.

### SHADOW_WGSL

```rust
const SHADOW_WGSL: Wgsl = _;
```

The struct `Shadows`, and `sun_shadow`, which reads the map.

### SURFACE_WGSL

```rust
const SURFACE_WGSL: Wgsl = _;
```

What a [`Kind`](kind.md) gets for each pixel, and what it gives: the structs `Pixel` and `Surface`.

### SURROUNDINGS_WGSL

```rust
const SURROUNDINGS_WGSL: Wgsl = _;
```

The functions that read the [`Surroundings`](surroundings.md), and `mirror_way`, for whoever draws the picture of
the sky.

### TONE_PASS

```rust
const TONE_PASS: &str = "tone";
```

The name of the pass that turns the light of the scene into colours of the screen, and then
smooths its edges. What belongs to the scene is drawn before it, and what lies over the
picture after it, so that text stays sharp.

### VEILS_WGSL

```rust
const VEILS_WGSL: [Wgsl; 2] = _;
```

`veil_left_at(pixel, depth) -> vec3f` tells how much light from some depth gets through see-through
surfaces. For passes after [`SEE_THROUGH_PASS`](index.md#see_through_pass) that draw something that stands between them,
such as sparks. It needs the bind group [`Veils::group`](veils.md#group).

## Type aliases

### CastGround

```rust
type CastGround = fn(&World, Position, Vec3, f32) -> Option<Hit>;
```

Says what a ray meets first, at most so many metres away.
