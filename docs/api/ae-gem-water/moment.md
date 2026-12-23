---
title: "Moment"
description: "A moment in the life of the sea."
kind: "resource"
package: "ae-gem-water"
source: "gems/water/shared/src/waves.rs"
generated: true
---

# Moment

```rust
use ae_gem_water::Moment;
```

A moment in the life of the sea.

## Fields

### 0

`u32`

The part of 3276.8 seconds that has passed, as a part of 2³².

## Functions

### after

```rust
fn after(time: Duration) -> Self
```

The moment when this time has passed, on a clock that everyone shares.

**Parameters**

- `time`: `Duration`

**Returns** `Self`

### seconds

```rust
fn seconds(self) -> f64
```

The seconds that have passed since it began again.

**Returns** `f64`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`, `Resource`
