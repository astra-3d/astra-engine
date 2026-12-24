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

- Patterns such as *Noise* and *Cells* are at a place in the world. On something that moves they stay behind, unless they get other places.
- Pictures are PNG or JPEG files. For numbers such as roughness, set `holds` of *Own texture* to `numbers`.
- *Opacity* has no effect yet.
- Regolith models have materials like all others.
- A server does not know materials.
