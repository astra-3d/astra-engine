---
title: "GraphError"
description: "Why the passes cannot be put in order."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/graph/plan.rs"
generated: true
---

# GraphError

```rust
use astra_engine_client::render::GraphError;
```

Why the passes cannot be put in order.

## Variants

### DuplicatePass

Two passes have this name.

- `&'static str`

### Cycle

These passes wait for each other.

- `Vec<&'static str>`

### NeverWritten

A pass reads a texture that no pass writes.

- `pass`: `&'static str`. The pass that reads
- `texture`: `&'static str`. The name of the texture

### ReadTooEarly

A pass has to run before all passes that write a texture that it reads.

- `pass`: `&'static str`. The pass
- `texture`: `&'static str`. The texture

## Traits

`Clone`, `Debug`, `Display`, `Eq`, `Error`, `PartialEq`
