---
title: "ae-gem-water"
description: "A gem with a sea: which waves the wind makes, and how high the water is at a place and a moment."
source: "gems/water/shared"
generated: true
---

# ae-gem-water

Water: a sea with waves that the wind makes, lakes and rivers, and things that float.

[`Sea`](sea.md) is how the sea is meant to be, and [`Waves`](waves.md) are the waves that follow from it.
[`Waves::surface`](waves.md#surface) answers how high the water is at a place and a [`Moment`](moment.md). It needs no
GPU, so a server can let ships float.

The sea is a sum of up to [`ACTIVE`](index.md#active) waves out of [`SLOTS`](index.md#slots) possible ones. A slot always
has the same length, direction and speed. The wind only decides how high its wave is, so
that a storm grows out of a calm sea without a jump.

Slots and moments are whole numbers, and numbers that wrap around take the place of a
distance that grows. A million kilometres away, the waves are as exact as in the middle
of the world. They repeat after 65.5 km and after 54.6 minutes, without a seam.

Waves shorter than 8 m are not in here. They carry little of the height, but most of what
light shows, so they belong to the drawing.

## All water

| | |
|---|---|
| [`Bed`](bed.md) | How deep the sea is, from a file that servers and clients share |
| [`Lake`](lake.md), [`River`](river.md) | Components; [`Bodies`](bodies.md) has all of them in a grid |
| [`Waters`](waters.md), [`WaterNow`](waternow.md) | Which water is at a place, how high, how deep, and how it flows |
| [`WaterMesh`](watermesh.md) | Lakes and rivers as triangles |
| [`FloatGem`](floatgem.md), [`Hull`](hull.md) | Things that float. Nothing runs without this gem |
| [`Waters::ride`](waters.md#ride) | How a ship lies on the water, for ships that others steer |

All of them have the waves of the one list in [`Waves`](waves.md).

## Shallow water

Over a shallow bottom, each wave keeps only a part of its height, and of its way to the
side: [`held`](index.md#held). Long waves feel the bottom first. The depth for it is [`Shallow::calm`](shallow.md#calm),
which rises at most [`STEEPEST`](index.md#steepest) metres per metre, so that no wave folds over. Lakes and
rivers have no room for long waves; that is [`Shallow::reach`](shallow.md#reach).

[`SHALLOW_WGSL`](index.md#shallow_wgsl) has the same for shaders, and a test compares both word for word:

```wgsl
// The part of a wave's height that is left. `number` is 2 pi divided by its length, `calm` the
// depth of `Shallow`, and `reach` the longest wave divided by 2 pi. It is exactly 1 for waves
// that do not feel the bottom.
fn held(number: f32, calm: f32, reach: f32) -> f32 {
    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
    let room = min(max(number * reach - 1.0, 0.0), 1.0);
    return feel * feel * (3.0 - 2.0 * feel) * room;
}

// How much more of it is left for each metre that the water gets deeper.
fn held_more(number: f32, calm: f32, reach: f32) -> f32 {
    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
    let room = min(max(number * reach - 1.0, 0.0), 1.0);
    return 4.0 * feel * (1.0 - feel) * number * room;
}
```

A vertex shader finds `calm` and `reach` where the water is *at rest*, and multiplies the
height, the way to the side and the slopes of each wave by `held`. In the end, the height of
all waves together is at least `-0.9 * calm`. For the exact normal, each wave also adds its
full height times `held_more` times the slope of `calm` to its slope. Without that, the
normal is a little off where waves run up a slope, and no height is wrong.

## Where waters meet

[`River::into_water`](river.md#into_water) makes a river come down to exactly the level of a lake or the sea
before the shore, without waves. These begin at 0 on their side of the shore too, so there
is no step. Beyond the shore the lake or the sea rules, and the river only adds its current,
less and less. [`Waters::river_mesh`](waters.md#river_mesh) has the same for drawing: points of the river in
another water have the level and waves of that water, and [`MeshPoint::share`](meshpoint.md#share) goes from 1
to 0. Draw the river after the other water, a little closer to the camera in depth, and
blend its color by `share`.

## Network

Nothing here replicates or persists by itself. Whoever has the same [`Sea`](sea.md), the same
[`Moment`](moment.md), the same [`Bed`](bed.md) and the same lakes and rivers has the same water. The bed is an
asset, and lakes and rivers belong to the map. A server has to send the sea and the moment.
Ticks do not serve as a moment, because each region counts its own. Floating things need
no more than what is replicated of any [`Transform`](../ae-world/transform.md); for ships of others, the place and the
heading are enough with [`Waters::ride`](waters.md#ride).

## Structs

| Name | What it is |
|---|---|
| [`Bed`](bed.md) | The bed of the sea: how high the ground is below it. |
| [`BedFile`](bedfile.md) | A bed on disk, for worlds whose bed does not fit into memory. |
| [`Bodies`](bodies.md) | All lakes and rivers of a world, in a grid. |
| [`Calm`](calm.md) | The water at a place without its waves. |
| [`Coast`](coast.md) | What a wave that runs to the shore needs to know of a place. |
| [`Detail`](detail.md) | How close to each other the points of a lake are. |
| [`Drift`](drift.md) | How a floating thing moves. |
| [`FloatGem`](floatgem.md) | Moves everything that has a [`Hull`](hull.md) with the water, in every tick. |
| [`Forces`](forces.md) | What water does to a hull, and gravity. |
| [`Hull`](hull.md) | Something that floats: a ship, a crate or a swimmer. |
| [`HullPart`](hullpart.md) | An upright part of a hull. |
| [`HullsMove`](hullsmove.md) | When hulls move, in `FixedUpdate`. |
| [`Lake`](lake.md) | A lake. |
| [`LakeShape`](lakeshape.md) | How a lake is meant to be. |
| [`Lifted`](lifted.md) | What surf does to the water at a place. |
| [`MeshPoint`](meshpoint.md) | A point of the surface at rest, with all that waves and light need there. |
| [`Moment`](moment.md) | A moment in the life of the sea. |
| [`Page`](page.md) | The bed of one sector. |
| [`Ride`](ride.md) | How a ship lies on the water, from [`Waters::ride`](waters.md#ride). |
| [`River`](river.md) | A river. |
| [`RiverPoint`](riverpoint.md) | A point in the middle of a river. |
| [`Sea`](sea.md) | How the sea is meant to be. |
| [`Shallow`](shallow.md) | What waves feel at a place. |
| [`Shore`](shore.md) | How the sea reaches the shore at a place. |
| [`Spectrum`](spectrum.md) | The energy of waves that a wind has made. |
| [`Surf`](surf.md) | The surf that a [`Sea`](sea.md) sends to its shores. |
| [`Surface`](surface.md) | The water at a place. |
| [`Water`](water.md) | The water at a place and a moment. |
| [`WaterGem`](watergem.md) | Keeps [`Waves`](waves.md) in step with [`Sea`](sea.md), and [`Bodies`](bodies.md) with entities that have a [`Lake`](lake.md) or a [`River`](river.md). |
| [`WaterMesh`](watermesh.md) | Triangles of a lake or a river. |
| [`WaterNow`](waternow.md) | All water, for systems. |
| [`Waters`](waters.md) | All water of a world: the sea, lakes and rivers. |
| [`Wave`](wave.md) | One wave. |
| [`Waves`](waves.md) | The waves of a [`Sea`](sea.md). |
| [`WavesFollow`](wavesfollow.md) | When [`Waves`](waves.md) follow a change of [`Sea`](sea.md), and [`Bodies`](bodies.md) those of lakes and rivers, in `FixedUpdate`. |

## Enums

| Name | What it is |
|---|---|
| [`Body`](body.md) | A lake or a river. |
| [`Kind`](kind.md) | Which water it is. |
| [`Refused`](refused.md) | What is wrong with the numbers of a lake or a river. |

## Functions

### held

```rust
fn held(number: f32, calm: f32, reach: f32) -> f32
```

The part of a wave's height that is left.

**Parameters**

- `number`: `f32`
- `calm`: `f32`
- `reach`: `f32`

**Returns** `f32`

### held_more

```rust
fn held_more(number: f32, calm: f32, reach: f32) -> f32
```

How much more of it is left for each metre that the water gets deeper.

**Parameters**

- `number`: `f32`
- `calm`: `f32`
- `reach`: `f32`

**Returns** `f32`

### longest_wave

```rust
fn longest_wave(size: f32) -> f32
```

How long the waves are that wind can make on water of this size, in metres.

Twice the length with the most energy in a storm of 20 m/s, from the same measurements as
[`Spectrum`](spectrum.md). 2 km of water give 14 m, and 10 km give 41 m.

**Parameters**

- `size`: `f32`

**Returns** `f32`

## Constants

### ACTIVE

```rust
const ACTIVE: usize = 96;
```

The most waves that a sea is made of.

### BED_BEFORE

```rust
const BED_BEFORE: f32 = 32.0;
```

The time to the shore that the number 0 stands for is this many seconds after a wave has
passed it: on land, times are negative.

### BED_HIGHEST

```rust
const BED_HIGHEST: f32 = 8.0;
```

And up to this many metres above the level. Higher land counts as being this high.

### BED_LOWEST

```rust
const BED_LOWEST: f32 = 256.0;
```

The bed is known down to this many metres below the level. No wave feels what is deeper, so
that counts as being just this deep.

### BED_QUADS

```rust
const BED_QUADS: usize = 128;
```

How many squares of the bed there are along a side of a sector.

### BED_SIDE

```rust
const BED_SIDE: usize = _;
```

How many points there are along a side. The last ones are also the first ones of the next
sector.

### BED_SPACING

```rust
const BED_SPACING: f32 = _;
```

The way from one point to the next, in metres.

### BED_STEPS

```rust
const BED_STEPS: f32 = 128.0;
```

How many steps of a point's numbers make a metre, or a second.

### HULL_PARTS

```rust
const HULL_PARTS: usize = 64;
```

The most parts that a hull can have.

### LAKE_POINTS

```rust
const LAKE_POINTS: usize = 16_384;
```

The most points that the outline and the islands of a lake can have together.

### RIVER_POINTS

```rust
const RIVER_POINTS: usize = 2_048;
```

The most points that a river can be given with. Longer ones are several rivers.

### SHALLOW_WGSL

```rust
const SHALLOW_WGSL: &str = "// How the bottom and the size of a water change its waves. `shallow.rs` has the same two\n// functions word for word, and a test compares them.\n\n// The part of a wave\'s height that is left. `number` is 2 pi divided by its length, `calm` the\n// depth of `Shallow`, and `reach` the longest wave divided by 2 pi. It is exactly 1 for waves\n// that do not feel the bottom.\nfn held(number: f32, calm: f32, reach: f32) -> f32 {\n    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);\n    let room = min(max(number * reach - 1.0, 0.0), 1.0);\n    return feel * feel * (3.0 - 2.0 * feel) * room;\n}\n\n// How much more of it is left for each metre that the water gets deeper.\nfn held_more(number: f32, calm: f32, reach: f32) -> f32 {\n    let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);\n    let room = min(max(number * reach - 1.0, 0.0), 1.0);\n    return 4.0 * feel * (1.0 - feel) * number * room;\n}\n";
```

The functions `held` and `held_more` for shaders. Their text is in the
crate docs.

### SHORT

```rust
const SHORT: f32 = 64.0;
```

Waves up to this many metres long repeat in every sector, so that one picture of a sector
can show them all. Among the longer ones nobody sees that.

### SLOTS

```rust
const SLOTS: usize = 256;
```

How many different waves there are to choose from.

### STEEPEST

```rust
const STEEPEST: f32 = 0.35;
```

By how many metres [`Shallow::calm`](shallow.md#calm) may change over one metre along x or z. With more, a
wave could fold over itself on its way to the shore.

## Type aliases

### BedPoint

```rust
type BedPoint = [u16; 4];
```

A point of the bed as it is stored and sent to a GPU, as four whole numbers:

0. The height of the ground: `level - 256 + n / 128` metres.
1. The depth that waves feel, as in [`Shallow::calm`](shallow.md#calm): `n / 128 - 2` metres.
2. How long a wave takes from here to the shore: `n / 128 - 32` seconds. Up to about 60 m
   from the shore on land, the seconds since it has passed the shore, and negative.
3. The way to the shore along x in the lower byte and along z in the upper one, both signed
   and multiplied by 127. The vector is 1 long up to 300 m from land, and gets shorter from
   there. At 600 m it is 0, as on land that no wave reaches, and there the third number is 0 too and means nothing.
