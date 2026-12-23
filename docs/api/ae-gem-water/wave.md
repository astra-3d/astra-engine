---
title: "Wave"
description: "One wave."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/waves.rs"
generated: true
---

# Wave

```rust
use ae_gem_water::Wave;
```

One wave.

## Fields

### times

`[i32; 2]`

How many times it fits into 65,536 m along x and z. It moves towards there.

### beats

`u32`

How many times it goes up and down in 3276.8 s.

### start

`u32`

Where it starts, as a part of 2³².

### height

`f32`

Its height above the middle, in metres.

## Functions

### number

```rust
fn number(&self) -> [f32; 2]
```

2π divided by the length in metres, along x and z.

**Returns** `[f32; 2]`

### turn

```rust
fn turn(&self, position: Position, moment: Moment) -> u32
```

How far the wave has come at a place that water has at rest, as a part of 2³². At 0 it
is highest there. The height of `position` does not matter.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)

**Returns** `u32`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
