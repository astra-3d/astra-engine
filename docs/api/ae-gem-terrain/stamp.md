---
title: "Stamp"
description: "A form of the ground in a square, from land or from a picture, for Sculptor::stamp."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/lay.rs"
generated: true
---

# Stamp

```rust
use ae_gem_terrain::Stamp;
```

A form of the ground in a square, from land or from a picture, for [`Sculptor::stamp`](sculptor.md#stamp).

## Fields

### height

`Option<f32>`

How many metres high it was where it comes from. None for a picture.

## Functions

### open

```rust
fn open(path: impl AsRef<Path>) -> Result<Self>
```

A picture in grey, where black changes nothing and white is highest. PNG, TIFF and raw
numbers, as in an [`Import`](import.md).

#### Errors

If it cannot be read or has more than 4096 pixels on a side.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** `Result<Self>`

## Traits

`Clone`, `Debug`, `PartialEq`
