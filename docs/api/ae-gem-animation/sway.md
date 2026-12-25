---
title: "Sway"
description: "How joints swing that hang on a body."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/sway.rs"
generated: true
---

# Sway

```rust
use ae_gem_animation::Sway;
```

How joints swing that hang on a body.

## Fields

### joints

`String`

The joint with which it begins. All below it swing too. Several can be named, with commas
between them. If it is empty, everything swings whose name says that it is hair, a tail, an ear, a
cape, a skirt and so on.

### firm

`f32`

How much it holds its form, from 0 for a chain to 1 for a stiff ear.

### calm

`f32`

How soon it comes to rest, from 0 to 1.

### heavy

`f32`

How much its weight counts. 1 is as on earth, and 0 is like under water.

### air

`f32`

How much the air holds it back when its body goes fast.

### bends

`f32`

How far all joints together may bend away from the movement, in degrees.

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
