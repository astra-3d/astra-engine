---
title: "Kinds"
description: "The pipelines of all kinds."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/kinds.rs"
generated: true
---

# Kinds

```rust
use astra_engine_client::render::Kinds;
```

The pipelines of all kinds. New ones are made beside the game, and until they are ready the
last one that worked is drawn, or the plain one.

## Functions

### mistake

```rust
fn mistake(&self, kind: KindId) -> Option<&str>
```

What is wrong with the newest shader of a kind, if it did not work.

**Parameters**

- `kind`: [`KindId`](kindid.md)

**Returns** `Option<&str>`

### is_ready

```rust
fn is_ready(&self, scene: &Scene) -> bool
```

Whether the newest shaders of all kinds are drawn, or have a mistake.

**Parameters**

- `scene`: [`&Scene`](scene.md)

**Returns** `bool`

## Traits

`Component`, `Resource`
