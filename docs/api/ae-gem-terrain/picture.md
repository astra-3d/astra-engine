---
title: "Picture"
description: "What is written by Land::export."
kind: "enum"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/import.rs"
generated: true
---

# Picture

```rust
use ae_gem_terrain::Picture;
```

What is written by [`Land::export`](land.md#export).

## Variants

### Heights

The heights, with 16 bits. Black is [`Scale::floor`](scale.md#floor), and white is 65535 steps higher.

### Layer

How much there is of one of the [`LAYERS`](index.md#layers), with 8 bits.

- `usize`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
