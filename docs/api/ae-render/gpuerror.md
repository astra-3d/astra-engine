---
title: "GpuError"
description: "Why there is no GPU to draw with."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/gpu.rs"
generated: true
---

# GpuError

```rust
use astra_engine_client::render::GpuError;
```

Why there is no GPU to draw with.

## Variants

### NoAdapter

No adapter is available, not even a software one.

- `RequestAdapterError`

### Unsupported

The adapter lacks something the renderer needs.

- `&'static str`

### NoDevice

The adapter refused to create a device.

- `RequestDeviceError`

### NoSurface

The window cannot be drawn to.

- `String`

## Traits

`Debug`, `Display`, `Error`
