---
title: "Branch"
description: "An object of SceneFile::tree."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/file.rs"
generated: true
---

# Branch

```rust
use astra_engine_client::scene::Branch;
```

An object of [`SceneFile::tree`](scenefile.md#tree).

## Fields

### object

[`&'a Object`](object.md)

The object.

### depth

`usize`

How many parents it is inside of.

### world

`Affine3A`

Where it is in the world.

### is_on

`bool`

Whether it and all its parents are turned on.

### has_children

`bool`

Whether something is inside of it.

## Traits

`Clone`, `Copy`, `Debug`
