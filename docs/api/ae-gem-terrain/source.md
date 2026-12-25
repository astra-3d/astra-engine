---
title: "Source"
description: "Land that can be cooked."
kind: "trait"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/cook.rs"
generated: true
---

# Source

```rust
use ae_gem_terrain::Source;
```

Land that can be cooked. Several threads ask at the same time.

## What it needs

### Ground

```rust
type Ground;
```

What it gives for a square.

### ground

```rust
fn ground(&self, corner: [f64; 2], side: f64) -> Result<Self::Ground>
```

Gets the land of a square, and around it as far as [`spacing`](source.md#spacing) or a few
metres. `corner` is its corner with the lowest x and z, and `side` the length of its sides.

#### Errors

If it cannot be read.

**Parameters**

- `corner`: `[f64; 2]`
- `side`: `f64`

**Returns** `Result<Self::Ground>`

## What it has

### spacing

```rust
fn spacing(&self) -> f32
```

How far apart the places are that it really knows, in metres. Finer land is not written, but
made when somebody comes near.

**Returns** `f32`
