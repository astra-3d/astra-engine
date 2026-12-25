---
title: "Test"
description: "Something that has to be so."
kind: "enum"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Test

```rust
use ae_gem_animation::Test;
```

Something that has to be so. The names are those of values.

## Variants

### Above

The value is greater.

- `String`
- `f32`

### Below

The value is less.

- `String`
- `f32`

### On

The value is not 0.

- `String`

### Off

The value is 0.

- `String`

### Fired

It was fired in this tick, see [`Figure::fire`](figure.md#fire).

- `String`

### For

It has been in this state for so many seconds.

- `f32`

### In

It is in a state inside of the one where the way begins, such as `Land`, or `Air/Land` for
one that is deeper.

- `String`

### During

The [moment](moment.md) with this name goes on, such as the time in which the next blow can
follow.

- `String`

### Any

One of these is so.

- [`Vec<Test>`](test.md)

### All

All of these are so.

- [`Vec<Test>`](test.md)

### Not

This is not so.

- [`Box<Test>`](test.md)

## Traits

`Clone`, `Debug`, `Deserialize`, `PartialEq`, `Serialize`
