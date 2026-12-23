---
title: "Refused"
description: "What is wrong with the numbers of a lake or a river."
kind: "enum"
package: "ae-gem-water"
source: "gems/water/shared/src/refused.rs"
generated: true
---

# Refused

```rust
use ae_gem_water::Refused;
```

What is wrong with the numbers of a lake or a river. Points are counted from 0, over the
outline first and then over the islands.

## Variants

### Value

This value is not a number, or not one that can be.

- `&'static str`

### Place

A point is not a number, or more than 16 km from the middle of the sector.

- `usize`

### TooFew

There are too few points: an outline needs three, and a river two.

### TooMany

There are too many points. The highest number is given.

- `usize`

### TooClose

A point is at the same place as the next one, or closer than 1 m in a river.

- `usize`

### Crosses

The outline crosses itself or an island: at the lines from these two points.

- `usize`
- `usize`

### IslandOutside

An island is not in the water. They are counted from 0.

- `usize`

### Uphill

The river goes up after this point.

- `usize`

### TooTight

The river turns more tightly than it is wide, after this point.

- `usize`

### NeverMeets

The river does not reach the other water.

## Traits

`Clone`, `Copy`, `Debug`, `Display`, `Eq`, `Error`, `PartialEq`
