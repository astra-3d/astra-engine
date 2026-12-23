---
title: "MainWindow"
description: "The main window."
kind: "resource"
package: "ae-platform"
source: "crates/ae-platform/src/runner.rs"
generated: true
---

# MainWindow

```rust
use astra_engine_client::prelude::*;
```

The main window. Present once it is open, which is before the first frame.

## Functions

| Name | What it does |
|---|---|
| [`handle`](#handle) | The window itself, to create a surface for it. |
| [`size`](#size) | Width and height in physical pixels. |
| [`presented_frames`](#presented_frames) | How many frames were handed to the screen so far. |
| [`mark_presented`](#mark_presented) | Tells that this frame was handed to the screen, which paces the loop. |

### handle

```rust
fn handle(&self) -> &Arc<Window>
```

The window itself, to create a surface for it.

**Returns** `&Arc<Window>`

### size

```rust
fn size(&self) -> [u32; 2]
```

Width and height in physical pixels. Both are 0 while it is minimised.

**Returns** `[u32; 2]`

### presented_frames

```rust
fn presented_frames(&self) -> u64
```

How many frames were handed to the screen so far.

**Returns** `u64`

### mark_presented

```rust
fn mark_presented(&mut self)
```

Tells that this frame was handed to the screen, which paces the loop. In frames
without it, such as when the window is hidden, the loop waits by itself.

## Traits

`Component`, `Debug`, `Resource`
