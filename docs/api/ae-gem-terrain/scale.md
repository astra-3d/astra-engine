---
title: "Scale"
description: "What the numbers in pages mean."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/files.rs"
generated: true
---

# Scale

```rust
use ae_gem_terrain::Scale;
```

What the numbers in pages mean. It is the same in the whole world, so that pages meet.

## Fields

### floor

`f32`

The height of 0, in metres.

### step

`f32`

The height between two numbers, in metres.

### empty

`f32`

The height of the ground where there is no land, in metres.

## Functions

### for_range

```rust
fn for_range(low: f32, high: f32) -> Self
```

The finest scale that has room for heights from `low` to `high`.

The step is a power of two between 1/64 m and 1 m.

**Parameters**

- `low`: `f32`
- `high`: `f32`

**Returns** `Self`

### number

```rust
fn number(&self, metres: f32) -> u16
```

The number for a height. Heights without a number get the nearest one that exists.

**Parameters**

- `metres`: `f32`

**Returns** `u16`

### metres

```rust
fn metres(&self, number: u16) -> f32
```

The height of a number.

**Parameters**

- `number`: `u16`

**Returns** `f32`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
