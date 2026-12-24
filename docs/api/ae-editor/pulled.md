---
title: "Pulled"
description: "What pulling has done since its beginning."
kind: "enum"
package: "ae-editor"
source: "crates/ae-editor/src/pull.rs"
generated: true
---

# Pulled

```rust
use ae_editor::Pulled;
```

What pulling has done since its beginning.

## Variants

### Moved

It went so many metres.

- `Vec3`

### Turned

It went around one of the axes, by radians.

- `usize`
- `f32`

## Functions

### turn

```rust
fn turn(self, axes: [Vec3; 3]) -> Option<Quat>
```

The turn around axes, which are those of the [`Handles`](handles.md) or others.

**Parameters**

- `axes`: `[Vec3; 3]`

**Returns** `Option<Quat>`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
