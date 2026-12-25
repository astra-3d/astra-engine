---
title: "Vegetation"
description: "The plants around the camera."
kind: "resource"
package: "ae-gem-vegetation-client"
source: "gems/vegetation/client/src/around.rs"
generated: true
---

# Vegetation

```rust
use ae_gem_vegetation_client::Vegetation;
```

The plants around the camera.

## Functions

### is_settled

```rust
fn is_settled(&self) -> bool
```

Whether all plants that the camera can see are there.

**Returns** `bool`

### count

```rust
fn count(&self) -> usize
```

How many plants are around the camera now.

**Returns** `usize`

## Traits

`Component`, `Default`, `Resource`
