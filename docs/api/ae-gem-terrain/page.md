---
title: "Page"
description: "The land of one page."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/page.rs"
generated: true
---

# Page

```rust
use ae_gem_terrain::Page;
```

The land of one page. Rows go from low to high z, and in a row x grows.

## Fields

### range

`[u16; 2]`

The lowest and the highest value in `heights`.

### heights

`Vec<u16>`

129 × 129. A [`Scale`](scale.md) turns them into metres.

### normals

`Vec<[i8; 2]>`

129 × 129: x and z of the direction away from the ground, where 127 is 1.

### weights

`[Vec<[u8; 4]>; 2]`

65 × 65 each: how much there is of the first four and the last four [`LAYERS`](index.md#layers).

## Functions

### flat

```rust
fn flat(height: u16) -> Self
```

Level ground of the first layer.

**Parameters**

- `height`: `u16`

**Returns** `Self`

### is_hole

```rust
fn is_hole(&self, height: usize) -> bool
```

Whether there is a hole at a height, by its number.

**Parameters**

- `height`: `usize`

**Returns** `bool`

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
