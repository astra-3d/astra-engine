---
title: "WaterNow"
description: "All water, for systems."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/waters.rs"
generated: true
---

# WaterNow

```rust
use ae_gem_water::WaterNow;
```

All water, for systems.

## Functions

| Name | What it does |
|---|---|
| [`waters`](#waters) | All water, for questions about any moment. |
| [`moment`](#moment) | The moment that the world is at. |
| [`at`](#at) | [`Waters::at`](waters.md#at) for now. |
| [`under`](#under) | [`Waters::under`](waters.md#under) for now. |

### waters

```rust
fn waters(&self) -> Waters<'_>
```

All water, for questions about any moment.

**Returns** [`Waters<'_>`](waters.md)

### moment

```rust
fn moment(&self) -> Moment
```

The moment that the world is at.

**Returns** [`Moment`](moment.md)

### at

```rust
fn at(&self, position: Position) -> Option<Water>
```

[`Waters::at`](waters.md#at) for now.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)

**Returns** [`Option<Water>`](water.md)

### under

```rust
fn under(&self, position: Position) -> Option<f32>
```

[`Waters::under`](waters.md#under) for now.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)

**Returns** `Option<f32>`

## Traits

`ReadOnlySystemParam`, `SystemParam`
