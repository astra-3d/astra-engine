---
title: "WindowGem"
description: "Opens the main window, collects Input, and runs frames."
kind: "gem"
package: "ae-platform"
source: "crates/ae-platform/src/runner.rs"
generated: true
---

# WindowGem

```rust
use astra_engine_client::prelude::*;
```

Opens the main window, collects [`Input`](../ae-input/input.md), and runs frames.

The environment variable `AE_EXIT_AFTER_FRAMES` ends the application after that many
frames, for smoke tests and measurements.

## Fields

### title

`String`

The title of the window.

### size

`[u32; 2]`

Width and height in logical pixels.

## Traits

`Clone`, `Debug`, `Default`, `Gem`
