---
title: "Clouds"
description: "The weather."
kind: "resource"
package: "ae-gem-clouds-client"
source: "gems/clouds/client/src/lib.rs"
generated: true
---

# Clouds

```rust
use ae_gem_clouds_client::Clouds;
```

The weather. All numbers without a unit go from 0 to 1.

## Fields

### coverage

`f32`

How much of the sky has clouds. At 0 there are none, and they cost nothing.

### kind

`f32`

Their form: 0 is a flat layer, 0.5 heaps, 1 towers with an anvil. Places differ from
each other around this.

### rain

`f32`

How dark and heavy they are.

### density

`f32`

How quickly light is lost in them, per metre. Real clouds have 0.02 to 0.1.

### bottom

`f32`

How high the bottom is, in metres.

### thick

`f32`

How far they reach up from there at most, in metres.

### high

[`HighClouds`](highclouds.md)

A second, thin layer high over them.

### wind

`[f32; 2]`

Metres per second along x and z.

## Constants

| Name | What it does |
|---|---|
| [`CLEAR`](#clear) | Nothing but a little ice high up. |
| [`CUMULUS`](#cumulus) | Single white heaps on a summer's day, with nothing over them. |
| [`BROKEN`](#broken) | Large heaps with some blue between them. |
| [`STRATOCUMULUS`](#stratocumulus) | A low layer of wide gray heaps. |
| [`STRATUS`](#stratus) | A low, even and gray layer. |
| [`OVERCAST`](#overcast) | A closed layer with darker and lighter parts. |
| [`NIMBOSTRATUS`](#nimbostratus) | A thick dark layer on a day when the rain does not stop. |
| [`CUMULONIMBUS`](#cumulonimbus) | Dark towers: a storm. |

### CLEAR

```rust
const CLEAR: Self = _;
```

Nothing but a little ice high up.

### CUMULUS

```rust
const CUMULUS: Self = _;
```

Single white heaps on a summer's day, with nothing over them. See [`Clouds::under`](clouds.md#under).

### BROKEN

```rust
const BROKEN: Self = _;
```

Large heaps with some blue between them.

### STRATOCUMULUS

```rust
const STRATOCUMULUS: Self = _;
```

A low layer of wide gray heaps.

### STRATUS

```rust
const STRATUS: Self = _;
```

A low, even and gray layer.

### OVERCAST

```rust
const OVERCAST: Self = _;
```

A closed layer with darker and lighter parts.

### NIMBOSTRATUS

```rust
const NIMBOSTRATUS: Self = _;
```

A thick dark layer on a day when the rain does not stop.

### CUMULONIMBUS

```rust
const CUMULONIMBUS: Self = _;
```

Dark towers: a storm.

## Functions

### under

```rust
const fn under(self, high: HighClouds) -> Self
```

The same weather with other clouds high up.

```rust
use ae_gem_clouds_client::{Clouds, HighClouds};

let evening = Clouds::CUMULUS.under(HighClouds::ALTOCUMULUS);
```

**Parameters**

- `high`: [`HighClouds`](highclouds.md)

**Returns** `Self`

### blend

```rust
fn blend(&self, other: &Self, part: f32) -> Self
```

The weather between this and another one, which is reached at `part` 1.

**Parameters**

- `other`: `&Self`
- `part`: `f32`

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
