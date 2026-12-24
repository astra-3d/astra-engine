---
title: "Way"
description: "A way from one state to another."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Way

```rust
use ae_gem_animation::Way;
```

A way from one state to another.

## Fields

### from

`Vec<String>`

The states in which it begins, or none for all of them.

### to

`String`

The state to which it leads.

### when

[`Vec<Test>`](test.md)

All of these have to be so.

### after

`Option<f32>`

It can be gone when so much of the movement is done. 1 is the end, and 2.5 is in the
third time.

### fade

`f32`

How many seconds it takes to go over.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
