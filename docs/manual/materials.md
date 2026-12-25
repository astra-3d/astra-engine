---
title: "Materials"
description: "Surfaces made of nodes: lava, rust, moss, holograms, and whatever else."
---

# Materials

A material says what a surface looks like. It is a graph of nodes in a file that ends with `.amaterial`. In Unreal this is a material, and in Unity a graph of Shader Graph.

Add the gem to the game:

```rust,no_run
use ae_gem_material_client::MaterialGem;
use astra_engine_client::prelude::*;

fn game() -> App {
    let mut app = App::new();
    app.add_gem(MaterialGem);
    app
}
```

Then give an object the part **Material** and choose a file. The scene `materials.ascene` of the example project has some to look at. **Single parts** gives the parts of a model materials of their own, in their order; an empty one is as **File** says, and without that it stays as in the model.

## In the editor

The panel **Material** opens these files. Add it to the project with `.panel(ae_gem_material_editor::panel())`, open it from the menu of panels, or double-click a file in **Project**.

- **Add a node** with the plus, with a right click, or by pulling a wire to an empty place. That offers only nodes that fit. The menu can be searched and says what each node does.
- **Wire** nodes from a dot on the right to a dot on the left. One number fits where a colour or a direction is asked for.
- **Click a node** and its values are beside it: those of inputs without a wire, and names. Without a node, everything is there that materials can set.
- **The preview** shows a ball, a box, or a model of the project. Turn it with the mouse.
- **A mistake** is written in the bar, and its node has a red edge. The last picture that worked stays.
- **Copy, paste and duplicate** work as everywhere, also from one material to another. Cmd+G, or Ctrl+G, puts nodes in a group with a name, and C adds a note.

For large graphs there are more buttons above the nodes:

- **Find a node of this graph** lists all nodes and notes by name. Choose one, and the view goes there.
- **Put the nodes in order** puts the chosen nodes on a line, with the same room between them, or in columns along the wires. Without a choice it takes all of them.
- **Make a file of the chosen nodes** moves them into a graph in the folder `nodes`, and puts one node in their place that looks the same. What a material can set stays outside. If the nodes are in a group, the file gets its name.
- **Preview only the chosen node** shows what comes out of one node, as light. Click it again to see everything. A game that runs is not changed by this.

Everything is saved by itself, and a game that runs shows each change before that. For a second material from the same nodes, choose **New one with other values** in the menu of files. It shows the values with an arrow beside each, which brings the original back.

## Many from one

A graph can have values with names: *Own number*, *Own colour* and *Own texture*. A second file can use the same graph with other values:

```json
{
  "from": "materials/lava.amaterial",
  "values": { "Glow": [0.05, 0.45, 1.0], "Strength": 2.5 }
}
```

This is ice from lava. Do this whenever two materials differ only in values: a graph has a shader of its own, which has to be made, and there can be 255 of them. Files like this one cost next to nothing, and a thousand of them are drawn together.

Colours in files are linear, from 0 to 1, or higher for light.

## Bumps and depth

All of this happens in the picture, without more triangles. The scene `surfaces.ascene` of the example project has it all.

- **Bumps from a texture** bends the surface as a normal map says, and goes to *Normal* of the surface. Set the texture to hold numbers. Green means up, as in glTF and OpenGL; meshes need no tangents. Two of them in a row, the first into *Normal* of the second, are added up.
- **Bumps from a height** does it for any number, such as noise, in metres.
- **Depth** is what others call parallax: put it between the coordinates and the textures, and joints between bricks really lie deeper. It takes a texture of heights and a depth in metres, and never more steps than can be seen.

## Holes, leaves and wind

- **Holes** of the node *Surface* leaves out everything whose *Opacity* is below 0.5, for leaves, fences and torn cloth. **Both sides** draws the back as well.
- **Moved by** moves the corners of the mesh. Lead *Wind* to it, or make a movement of your own: it is a way in the world, in metres. **Moves at most** is how far that can be. More is held back, and everything in the scene is drawn from so much further outside of the picture, so keep it small.
- *Wind* bends more the higher something is above its root. For a mesh whose root is elsewhere, give it other *Metres above the root*.
- What needs neighbouring pixels, such as *Bumps* and *Depth*, cannot move corners. The message says so at the node.

A glTF model with holes gets a material with holes by itself.

## Glass, holograms and flames

Turn on **See-through** at the node *Surface*. Things behind it are then seen, and more can be set. The scene `glass.ascene` has a ball of glass, frosted and coloured panes, a hologram, a shield, and a sword on fire.

- **Opacity** is how much there is of the surface at all. At 0 only its **Own light** is left, which is added to what is behind: that suits flames and holograms.
- **Lets through** is the colour of light that goes through it. White is clear glass, and red leaves only red.
- **Bends light** is 0.5 for glass and 0.33 for water, and **Metres thick** says how far that shifts what is behind it. **Blurs** makes frosted glass.
- **Soft edge** is 0 where the surface touches something solid, so smoke does not end in a hard line, and a shield can glow where it meets the ground.
- **Picture behind** gives the solid things behind it as a colour, moved and blurred as you like, such as for hot air.

Nothing has to be sorted: a hundred panes, a hologram inside of a shield, and sparks between them are drawn as they stand, in whatever order they were made. Two limits: see-through things are not seen bent through each other, only solid ones are, and mirrors do not show them. A glTF model with see-through materials gets them by itself.

## Varnish, cloth, scratches and skin

The node *Surface* has inputs for things that colour and roughness cannot say. Each costs something only in materials that use it. The scene `gallery.ascene` has them side by side.

- **Varnish** is a smooth layer over the rest, as on cars, wet stone or polished wood. It has a roughness and a normal of its own, so the paint below can be rough and bumpy.
- **Fuzz** is a colour of fibres that stand up, and shines at the rim: velvet, felt, dust, peaches.
- **Stretched shine** is for brushed metal, hair and old records. **Along scratches** is the direction of the scratches in the world. Without one they go round the thing, as on a lathe.
- **Light inside** is how far each colour gets below the surface, for skin, wax and marble. Red goes further than blue in skin. **Thin as a leaf** lets light through from behind, for leaves, paper and ears.

## Mirrors

Everything that is smooth or of metal mirrors the sky of the gem for the atmosphere: sun, clouds, horizon and ground. Without that gem it mirrors an even light.

**Mirrors what is near** at the node *Surface* also shows other things in it: a wet street, a polished floor, a car in a showroom. Such a surface is drawn a second time, so give it to those that need it. It only knows what is in the picture. What is outside of it, or on the side that you cannot see, becomes sky, and so does the lower side of a ball that stands on a mirror. See-through things are not in it.

## Stickers, stains and holes of bullets

Turn on **Lies on others** at the node *Surface*, and the material is a decal. Give it to a box: whatever solid is inside of the box gets the look, seen from above, as much as **Opacity** says. For a wall, turn the box by 90 degrees. *Coordinates* go across the box from 0 to 1. Decals lie on land and on models too, thousands of them are drawn together, and they do not follow bones.

## Glow

The part **Glow** on any object of a scene, such as the camera, gives bright things a soft glow, as a lens does. *Strength* 0.05 is a good camera. It counts for the whole picture. Programs set `Look::glow`. How bright something is comes from **Own light**: a lamp or a sword needs values far above 1.

## Choices and quality

- **Switch** takes one of two inputs, by a click at the node. Only the one that is chosen gets into the shader, so the other costs nothing.
- **By quality** has an input for small, medium and large GPUs. A game chooses for all materials with `materials.set_quality(&mut scene, Quality::Low)`, which makes their shaders again.

## Textures on large surfaces

- **Texture without repeats** shows another part of the texture from spot to spot, so that a field does not look like tiles.
- **Scatter a picture** puts it down many times, each somewhere else, turned and of another size: leaves, stains, footprints. This is also called texture bombing.
- **Texture from three sides** is for things without good coordinates, such as rocks.

## Layers

A whole material can be a layer in another one: snow on bricks, puddles between stones. **Add a node** lists every material of the project under *Materials*, each with a pin **Look** for all that it looks like. **One over the other** mixes two looks, as much as a number says, and the result goes into **Look** of the node *Surface*. The scene `layers.ascene` shows it.

- **By height** lets a layer fill the low places first. A material can give its height with a node *Output*.
- The pins on the left of a layer are the *own* values of that material. Set them there, or wire something to them. **Coordinates** moves and scales everything in it.
- **Look** makes a layer from colours and numbers, or changes a few things of another look. **Out of a look** takes one apart.

Only what is seen in the end is worked out, but each layer costs as much as its material does alone.

## Painting

The node **Paint** gives four numbers from 0 to 1: how much of four kinds of paint a brush has put there. What they mean is up to the graph. Lead the first into *One over the other* with snow above, and it is snow; let another make the surface dark and smooth, and it is water. `painted-cobbles.amaterial` in the example project has snow, moss, water and embers, and `scenes/painted.ascene` shows it.

1. Give the object a material with the node *Paint*.
2. Click the brush on top of the scene. That is the mode **Paint**, which a project adds with `.panel(ae_gem_material_editor::paint())`.
3. Drag over the object in the scene. A stroke stays on the object where it began.

`[` and `]` make the brush smaller and larger, and ⇧ takes paint away. ⌘Z takes back the last stroke while the mode is on. Escape, or one of the tools of the scene, leaves it.

Give each kind of paint a name: select the node *Paint*, and write into *Name of "First"* and so on at the side. The node then shows the names at its outputs, and the brush offers *Snow* in place of *First*.

The first stroke gives the object the part **Paint** and a file in the folder `paint`, which is written after each stroke. *Finest* in that part says how small a spot can be, for a new file; half of that takes about four times the memory. Copies of an object share the file until you paint one of them. Paint needs no texture coordinates and goes along when the object moves. It does not follow bones, so characters that move cannot be painted well.

Scripts paint too, such as footprints or burns:

```rust,no_run
use ae_gem_material_client::{Brush, Paints};
use astra_engine_client::prelude::*;

script! {
    /// Leaves a trail on the ground.
    pub struct Trail {
        /// What it walks on.
        ground: Option<Entity>,
    }
}

impl Script for Trail {
    fn update(&mut self, me: &mut Me) {
        let brush = Brush {
            radius: 0.2,
            ..Brush::default()
        };
        if let Some(ground) = self.ground {
            me.paint(ground, me.position(), &brush);
        }
    }
}
```

What scripts paint is not saved.

## Land

Land of the terrain gem can have a material in place of its plain colours. The node **Land** says how much there is of each of its eight layers, such as grass, rock and snow. Coordinates are in metres.

```rust,ignore
materials.open(folder_of_the_project);
land.0 = Some(materials.shared(&mut scene, "materials/land.amaterial"));
```

Layers get names in the same way as paint. Programs ask for them:

```rust,ignore
for layer in materials.land_layers("materials/land.amaterial") {
    println!("{} {}", layer.name, layer.is_used);
}
```

There are always eight, and four from `paint_layers`, or none if the material does not look at them. `is_used` is false for those that change nothing. `materials.file_of(id)` finds the file of a material.

`land` is the resource `LandMaterial`. Try `cargo run --release -p ae-gem-terrain-client --example land`. The layers themselves come from the files of the land; there is no brush for them yet.

## Parts to use again

What you need in many materials can be a graph of its own. Give it one or more nodes **Output**, each with a name, and it is in the menu of all other graphs under *Own parts*. What goes in are its *own* values and nodes **Input**, from top to bottom. A change of the part reaches every material that uses it, also while a game runs. By itself, it shows its first output.

## Your own WGSL

If there is no node for something, write one. Put a file that ends with `.wgsl` into the project, and it is in the menu under *Own WGSL*. The last function of the file is the node; what it takes and gives are its pins.

```wgsl
// Rings that go out from the middle.
//= size 0.1

fn rings(at: Pixel, uv: vec2f, size: f32) -> f32 {
    return sin(length(uv - 0.5) / size - at.time * 4.0) * 0.5 + 0.5;
}
```

- The comment at the top is what the menu says. `//= size 0.1` is what a pin has without a wire.
- Pins are `f32`, `vec2f`, `vec3f`, `vec4f`, `Surface` for a look, and `u32` for a texture, which `look_up(texture, uv)` reads. If the function gives a struct, each member is a pin.
- `at: Pixel` is no pin. It has everything about the pixel: `world`, `own`, `eye`, `far`, `normal`, `uv`, `time`.
- `uv`, `normal` and `place` are those of the pixel without a wire.
- The file can have more functions, structs and constants. Their names do not get in the way of other files. `noise(place, layers)` and the other functions of the nodes are there too.

A mistake is told with its line, and the last version that worked stays.

A gem brings nodes along in the same way, with `Materials::give("snow/sparkle.wgsl", text)` in its `build`.

## From scripts

```rust,no_run
use ae_gem_material_client::Painted;
use astra_engine_client::prelude::*;

script! {
    /// Glows more the longer it lies in the fire.
    pub struct Blade {
        /// How fast it gets hot.
        speed: f32 = 0.5,
        /// How hot it is at first.
        heat: f32 = 0.0,
    }
}

impl Script for Blade {
    fn start(&mut self, me: &mut Me) {
        me.wear("materials/lava.amaterial");
    }

    fn update(&mut self, me: &mut Me) {
        self.heat = (self.heat + self.speed * me.delta()).min(4.0);
        me.set_material("Strength", self.heat);
    }
}
```

`set_material` changes a value only for this object, in every picture if you like. No shader is made for it. Colours are `[red, green, blue]`, and textures are paths of files.

## While you work

Save a file, also from another program, and everything that has it changes, while the game runs too. If a graph has a mistake, the last version that worked stays, and the console says which node is wrong. New shaders are made beside the game, so nothing stops; until the first one is ready, things are plain.

## Good to know

- Numbers for coordinates also fit where three are asked for, except at the surface; the third one is 0.
- There are no colours of corners yet. Use *Paint* or a texture.
- Patterns such as *Noise* and *Cells* are at a place in the world. On something that moves they stay behind, unless they get *Place on the thing*.
- Pictures are PNG or JPEG files. For numbers such as roughness, set `holds` of *Own texture* to `numbers`.
- See-through things cost more than solid ones, as each is drawn three times. Without any, they cost nothing.
- *Number of the thing* makes a thousand things of one material differ, without values for each.
- Regolith models have materials like all others.
- A server does not know materials.
