---
title: "PlantKind"
description: "A kind of plant, or of rocks, or of anything else that stands around in large numbers."
kind: "struct"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/kind.rs"
generated: true
---

# PlantKind

```rust
use ae_gem_vegetation::PlantKind;
```

A kind of plant, or of rocks, or of anything else that stands around in large numbers.

## Fields

### id

`u8`

Its number in the files. No two kinds of a garden have the same one.

### name

`String`

What people call it.

### models

`Vec<String>`

The files of its models in the project. Each plant has one of them.

### density

`f32`

How many there are on 100 m² where it is dense.

### gap

`f32`

No two are closer than this, in metres.

### size

`[f32; 2]`

The smallest and the largest, where 1 is as large as the model.

### turns

`bool`

Whether each one looks another way.

### lean

`f32`

How far they lean at most, in degrees.

### align

`f32`

0 stands upright, and 1 stands straight on the slope.

### sink

`f32`

How deep they are in the ground, in metres.

### slope

`[f32; 2]`

The ground that they like, in degrees. 0 is level.

### height

`[f32; 2]`

The heights that they like, in metres.

### layers

`Vec<u8>`

The ground layers that they like, by their numbers. None means that all are fine.

### clumps

`f32`

How much of the ground is left free between groups of them, from 0 to 1.

### clump_size

`f32`

How large such groups are, in metres.

### grows

`bool`

Whether they grow by themselves wherever they like it.

### reach

`f32`

How far away they can be seen, in metres.

### solid

`f32`

How thick the trunk is that nobody can walk through, as its radius in metres. 0 for none.

### tall

`f32`

How high that is, in metres.

## Constants

### DENSEST

```rust
const DENSEST: f32 = 4000.0;
```

The most of them on 100 m² that can be asked for.

## Functions

### cell_size

```rust
fn cell_size(&self) -> u8
```

The length of the cells that it is loaded in, as a power of two times 32 m, for
[`CellId::size`](cellid.md#size). They are short for what is only seen from close by.

**Returns** `u8`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
