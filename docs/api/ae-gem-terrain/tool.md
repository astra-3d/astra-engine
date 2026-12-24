---
title: "Tool"
description: "What a touch of the brush does."
kind: "enum"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/sculpt.rs"
generated: true
---

# Tool

```rust
use ae_gem_terrain::Tool;
```

What a touch of the brush does.

## Variants

### Raise

Lifts the ground by so many metres at full strength, or lowers it.

- `f32`

### Smooth

Makes it more even.

### Flatten

Brings it to a height in metres.

- `to`: `f32`. The height in metres
- `which`: [`Flattens`](flattens.md). What is changed

### Steps

Cuts it into steps of a height in metres.

- `f32`

### Noise

Lifts and lowers it without order.

- `size`: `f32`. How far apart hills are, in metres
- `height`: `f32`. How high they get at full strength, in metres
- `seed`: `u32`. Another number gives other hills

### Slide

Lets loose ground slide down where it is steeper than this: the height over the length.

- `f32`

### Rain

Lets so many drops of rain run down, which carry ground along.

- `drops`: `f32`. For each 100 m²
- `seed`: `u32`. Another number gives other drops

### Erase

Brings it back to the height of land that nobody has touched.

### Paint

Puts more of one of the [`LAYERS`](index.md#layers) there, by its number.

- `usize`

### Dig

Makes a hole into the ground, such as for a cave.

### Fill

Closes holes.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
