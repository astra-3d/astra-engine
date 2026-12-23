---
title: "WaterLook"
description: "The light that comes out of the water."
kind: "resource"
package: "ae-gem-water-client"
source: "gems/water/client/src/lib.rs"
generated: true
---

# WaterLook

```rust
use ae_gem_water_client::WaterLook;
```

The light that comes out of the water.

## Fields

### deep

`[f32; 3]`

The part of the light that deep water sends back up. Clear oceans are blue, and coasts
with algae are green.

### crest

`[f32; 3]`

The light that comes through crests when the sun is behind them.

### foam

`[f32; 3]`

The colour of foam.

### foam_amount

`f32`

How much foam there is, as a multiple of what is on real seas with this wind.

### spray

`f32`

Strength of surface froth and drops at beach impacts. From 0 (off) to 2, normally 1.

### flows

`bool`

Whether the water close to the camera really flows: it breaks, runs up the beach, drains and
slows down the next wave. Without it, the shore shows only the formula that servers know.

### see_through

`bool`

Whether one can see into the water. Without it water costs less, and hides everything
that is in it from an eye above.

### absorb

`[f32; 3]`

The part of red, green and blue light that a metre of water takes. Clear water takes
red first, and murky water takes all.

### glow

`[f32; 3]`

The light that fills the water around an eye that is in it, for a white sky.

### caustics

`f32`

How strong the pattern of light on the ground is. 1 is what the waves make of it.

### shafts

`f32`

How strong shafts of light in the water are. 1 is what the waves make of them.

### scatter

`[f32; 3]`

The part of red, green and blue light that a metre of water turns aside. It makes things
fade into the colour of the water. In clear water one sees about four divided by this and
[`WaterLook::absorb`](waterlook.md#absorb) far.

### adapt

`f32`

How far an eye in the water gets used to there being less light the deeper it is: 0 not
at all, and with 1 all depths are equally bright.

### motes

`f32`

How many small things float in the water, up to 1.

### sand

`f32`

How strong the ripples and patches in the sand on the bed of the sea are, for an eye under
water. 0 leaves the land as it is, which is right if its own textures have them.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
