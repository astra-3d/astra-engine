---
title: "HighClouds"
description: "A thin layer of clouds high up."
kind: "struct"
package: "ae-gem-clouds-client"
source: "gems/clouds/client/src/lib.rs"
generated: true
---

# HighClouds

```rust
use ae_gem_clouds_client::HighClouds;
```

A thin layer of clouds high up. It is one of three things, or something between them: small
heaps, an even veil, or streaks of ice if both are 0.

## Fields

### coverage

`f32`

How much of the sky it has. At 0 there is none.

### altitude

`f32`

How high it is, in metres.

### heaps

`f32`

How much of it is small heaps that stand in groups and rows.

### size

`f32`

How wide one of these heaps is, in metres.

### rows

`f32`

How much the heaps stand in rows. With 0 they are soft lumps that run into each other.

### veil

`f32`

How much of it is an even veil.

### density

`f32`

How much light it takes: 0.5 is thin ice, and with 5 the sun does not show any more.

## Constants

| Name | What it does |
|---|---|
| [`NONE`](#none) | No clouds high up. |
| [`CIRRUS`](#cirrus) | Streaks of ice. |
| [`CIRROSTRATUS`](#cirrostratus) | A thin veil of ice, through which the sun shines. |
| [`CIRROCUMULUS`](#cirrocumulus) | Many small white heaps in rows, like the scales of a fish. |
| [`ALTOCUMULUS`](#altocumulus) | Soft lumps in patches, with a gray side. |
| [`ALTOSTRATUS`](#altostratus) | A gray sheet, through which the sun is a pale spot at most. |

### NONE

```rust
const NONE: Self = _;
```

No clouds high up.

### CIRRUS

```rust
const CIRRUS: Self = _;
```

Streaks of ice.

### CIRROSTRATUS

```rust
const CIRROSTRATUS: Self = _;
```

A thin veil of ice, through which the sun shines.

### CIRROCUMULUS

```rust
const CIRROCUMULUS: Self = _;
```

Many small white heaps in rows, like the scales of a fish.

### ALTOCUMULUS

```rust
const ALTOCUMULUS: Self = _;
```

Soft lumps in patches, with a gray side.

### ALTOSTRATUS

```rust
const ALTOSTRATUS: Self = _;
```

A gray sheet, through which the sun is a pale spot at most.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
