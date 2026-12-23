---
title: "Waves"
description: "The waves of a Sea."
kind: "resource"
package: "ae-gem-water"
source: "gems/water/shared/src/waves.rs"
generated: true
---

# Waves

```rust
use ae_gem_water::Waves;
```

The waves of a [`Sea`](sea.md).

## Functions

| Name | What it does |
|---|---|
| [`of`](#of) | The waves that the wind of this sea has made. |
| [`list`](#list) | The waves, from the longest to the shortest. |
| [`surf`](#surf) | What reaches the shores. |
| [`level`](#level) | The height of the water without waves. |
| [`aside`](#aside) | How far water moves to the side, as a part of its way up. |
| [`significant_height`](#significant_height) | The mean height of the highest third of the waves, from trough to crest. |
| [`surface`](#surface) | The water above or below a place. |
| [`highest`](#highest) | How high the water can be over its level at most, in metres. |
| [`are_too_long`](#are_too_long) | Whether all waves are gone in water with this [`Shallow::reach`](shallow.md#reach). |
| [`surface_over`](#surface_over) | The water above or below a place that is not deep everywhere. |
| [`moving_surface`](#moving_surface) | The same, and how fast the water itself moves there with the waves, in metres per second. |

### of

```rust
fn of(sea: &Sea) -> Self
```

The waves that the wind of this sea has made.

**Parameters**

- `sea`: [`&Sea`](sea.md)

**Returns** `Self`

### list

```rust
fn list(&self) -> &[Wave]
```

The waves, from the longest to the shortest.

**Returns** [`&[Wave]`](wave.md)

### surf

```rust
fn surf(&self) -> Surf
```

What reaches the shores. It is not part of [`surface`](waves.md#surface), but of
[`Waters::at`](waters.md#at).

**Returns** [`Surf`](surf.md)

### level

```rust
fn level(&self) -> f32
```

The height of the water without waves.

**Returns** `f32`

### aside

```rust
fn aside(&self) -> f32
```

How far water moves to the side, as a part of its way up.

**Returns** `f32`

### significant_height

```rust
fn significant_height(&self) -> f32
```

The mean height of the highest third of the waves, from trough to crest. This is the
number in weather reports.

**Returns** `f32`

### surface

```rust
fn surface(&self, position: Position, moment: Moment) -> Surface
```

The water above or below a place. The height of `position` does not matter.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)

**Returns** [`Surface`](surface.md)

### highest

```rust
fn highest(&self) -> f32
```

How high the water can be over its level at most, in metres. Without surf.

**Returns** `f32`

### are_too_long

```rust
fn are_too_long(&self, reach: f32) -> bool
```

Whether all waves are gone in water with this [`Shallow::reach`](shallow.md#reach).

**Parameters**

- `reach`: `f32`

**Returns** `bool`

### surface_over

```rust
fn surface_over(
    &self,
    position: Position,
    moment: Moment,
    under: impl Fn([f32; 2]) -> Shallow,
) -> Surface
```

The water above or below a place that is not deep everywhere. The level is that of the
sea; for another water, add the difference.

`under` says what waves feel at the place that is this many metres from `position`
along x and z. Over deep water this is [`surface`](waves.md#surface), to the last bit.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)
- `under`: [`impl Fn([f32; 2]) -> Shallow`](shallow.md)

**Returns** [`Surface`](surface.md)

### moving_surface

```rust
fn moving_surface(
    &self,
    position: Position,
    moment: Moment,
    under: impl Fn([f32; 2]) -> Shallow,
) -> (Surface, Vec3)
```

The same, and how fast the water itself moves there with the waves, in metres per
second.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)
- `under`: [`impl Fn([f32; 2]) -> Shallow`](shallow.md)

**Returns** [`(Surface, Vec3)`](surface.md)

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`, `Resource`
