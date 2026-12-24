---
title: "Touch"
description: "Where something that is Held touches the scene."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/held.rs"
generated: true
---

# Touch

```rust
use ae_editor::Touch;
```

Where something that is [`Held`](held.md) touches the scene.

## Fields

### object

[`ObjectId`](../ae-scene/objectid.md)

What is there.

### place

`Vec3`

The place in the scene.

### is_first

`bool`

It is the first one of a stroke.

### is_opposite

`bool`

The shift key is held, for the opposite of what it does.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
