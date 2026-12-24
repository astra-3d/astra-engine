---
title: "Screen"
description: "What the next frame is drawn on."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/schedule.rs"
generated: true
---

# Screen

```rust
use astra_engine_client::render::Screen;
```

What the next frame is drawn on. Whoever shows the frames sets it before each
[`Render`](../ae-app/render.md), or in [`RenderSet::Start`](renderset.md#start).

## Fields

### size

`[u32; 2]`

Width and height in pixels. Both are 0 as long as there is none.

### has_overlay

`bool`

Whether what lies over the picture is drawn, such as the interface of a game. An editor
turns it off while it looks at a scene from elsewhere.

## Functions

### of

```rust
fn of(size: [u32; 2]) -> Self
```

A screen of this size, with everything on it.

**Parameters**

- `size`: `[u32; 2]`

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`, `Resource`
