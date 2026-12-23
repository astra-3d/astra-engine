---
title: "Spectrum"
description: "The energy of waves that a wind has made."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/sea.rs"
generated: true
---

# Spectrum

```rust
use ae_gem_water::Spectrum;
```

The energy of waves that a wind has made. Drawing needs it for waves that are not in
[`Waves`](waves.md).

## Fields

### towards

`f64`

The direction of the wind, as an angle from x to z.

### peak

`f64`

The frequency with the most energy, in radians per second.

### strength

`f64`

How much energy there is in all.

## Functions

### energy

```rust
fn energy(&self, number: f64) -> f64
```

The mean square of the height, per octave of the wave number divided by ln 2, for all
directions together. `number` is 2π divided by the length.

**Parameters**

- `number`: `f64`

**Returns** `f64`

### share

```rust
fn share(&self, number: f64, direction: f64) -> f64
```

Which share of the waves with this number goes into `direction`, per radian.

**Parameters**

- `number`: `f64`
- `direction`: `f64`

**Returns** `f64`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
