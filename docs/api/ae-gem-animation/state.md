---
title: "State"
description: "Something that a character does until a way leads to another state."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# State

```rust
use ae_gem_animation::State;
```

Something that a character does until a way leads to another state.

## Fields

### name

`String`

Its name.

### does

[`Does`](does.md)

Which movements it shows.

### speed

[`Much`](much.md)

2 is twice as fast.

### mirrored

`bool`

Left and right change places, so that a blow with the right hand is one with the left.

### once

`bool`

Stops at the end, and does not begin again.

### fits

`bool`

The movement is as fast as the feet have to be, by how fast the character goes.

### travels

`bool`

How far the root of the skeleton goes is told to scripts, and the shape stays.

### at

`Option<[f32; 2]>`

Where an editor shows it.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
