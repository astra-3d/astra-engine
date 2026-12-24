---
title: "Handles"
description: "Arrows or rings around a place of a scene."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/pull.rs"
generated: true
---

# Handles

```rust
use ae_editor::Handles;
```

Arrows or rings around a place of a scene.

## Fields

### turns

`bool`

Rings that turn, or arrows that move.

### at

`Vec3`

Where they are.

### axes

`[Vec3; 3]`

Along what they go.

## Functions

### under

```rust
fn under(&self, lens: Lens, p: Point) -> Option<Grip>
```

The handle under the pointer.

**Parameters**

- `lens`: [`Lens`](lens.md)
- `p`: `Point`

**Returns** [`Option<Grip>`](grip.md)

### take

```rust
fn take(&self, lens: Lens, grip: Grip, p: Point) -> Option<Pull>
```

Takes hold of a handle.

**Parameters**

- `lens`: [`Lens`](lens.md)
- `grip`: [`Grip`](grip.md)
- `p`: `Point`

**Returns** [`Option<Pull>`](pull.md)

### paint

```rust
fn paint(&self, cx: &mut PaintCx<'_>, lens: Lens, held: Option<Grip>)
```

Draws them. The one that is held or under the pointer is white.

**Parameters**

- `cx`: `&mut PaintCx<'_>`
- `lens`: [`Lens`](lens.md)
- `held`: [`Option<Grip>`](grip.md)

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
