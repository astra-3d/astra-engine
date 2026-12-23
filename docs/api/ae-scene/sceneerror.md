---
title: "SceneError"
description: "Why a scene cannot be used."
kind: "enum"
package: "ae-scene"
source: "crates/ae-scene/src/file.rs"
generated: true
---

# SceneError

```rust
use astra_engine_client::scene::SceneError;
```

Why a scene cannot be used.

## Variants

### File

The file cannot be read or written.

- `Error`

### TooLarge

It is larger than any scene.

### Format

It is not a scene file.

- `Error`

### Newer

It is from a newer version of the engine.

- `u32`

### Damaged

Something in it contradicts itself.

- `&'static str`

## Traits

`Debug`, `Display`, `Error`
