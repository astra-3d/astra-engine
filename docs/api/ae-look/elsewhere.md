---
title: "Elsewhere"
description: "On a camera whose picture is taken from somewhere else for now, as by a film."
kind: "component"
package: "ae-look"
source: "crates/ae-look/src/view.rs"
generated: true
---

# Elsewhere

```rust
use astra_engine::prelude::*;
```

On a camera whose picture is taken from somewhere else for now, as by a film. The entity stays
where it is, so that nothing that moves the camera has to know about it. It is shown as it is
here, also between ticks: whoever sets it does so in each frame.

## Fields

### camera

[`Camera`](camera.md)

How it sees.

### sector

[`Sector`](../ae-world/sector.md)

Where it is.

### transform

[`Transform`](../ae-world/transform.md)

Where it is there, and how it is turned.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
