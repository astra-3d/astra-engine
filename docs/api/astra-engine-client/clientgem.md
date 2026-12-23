---
title: "ClientGem"
description: "The window and the renderer of a client."
kind: "gem"
package: "astra-engine-client"
source: "crates/astra-engine-client/src/present.rs"
generated: true
---

# ClientGem

```rust
use astra_engine_client::ClientGem;
```

The window and the renderer of a client.

It draws entities with a [`MeshInstance`](../ae-render/meshinstance.md), seen by the entity with
a [`Camera`](../ae-render/camera.md).

Other gems add their passes in the [`RenderStartup`](../ae-render/renderstartup.md) schedule.

## Fields

### window

[`WindowGem`](../ae-platform/windowgem.md)

The main window.

## Constants

### CLEAR_PASS

```rust
const CLEAR_PASS: &'static str = "clear";
```

The name of the pass that clears the screen, before anything else draws to it.

## Traits

`Clone`, `Debug`, `Default`, `Gem`
