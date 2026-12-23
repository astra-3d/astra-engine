---
title: "FrameTime"
description: "The frame that is running."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# FrameTime

```rust
use astra_engine::prelude::*;
```

The frame that is running.

## Fields

### frame

`u64`

The number of the frame, starting with 1.

### delta

`Duration`

Time since the previous frame. A window evens it out, and over many frames it is real
time.

### real

`Duration`

The same without [`GameSpeed`](gamespeed.md), for menus that move while the game is paused.

### fraction

`f32`

How far real time is between the last tick and the next, from 0 up to 1.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
