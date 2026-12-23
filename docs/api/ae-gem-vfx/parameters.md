---
title: "Parameters"
description: "Effects use their file values unless overridden."
kind: "struct"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/controls.rs"
generated: true
---

# Parameters

```rust
use ae_gem_vfx::Parameters;
```

Effects use their file values unless overridden.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Validate a whole set before replacing any current values. |
| [`tint`](#tint) | Linear RGB after applying strength. |
| [`size`](#size) | Multiplier for diameter or strip width. |
| [`target`](#target) | Override the lightning destination. |

### new

```rust
fn new(values: &[(&str, Value)]) -> Option<Self>
```

Validate a whole set before replacing any current values.
Names are exact and each can occur only once.

**Parameters**

- `values`: [`&[(&str, Value)]`](value.md)

**Returns** `Option<Self>`

### tint

```rust
fn tint(self) -> [f32; 3]
```

Linear RGB after applying strength.

**Returns** `[f32; 3]`

### size

```rust
fn size(self) -> f32
```

Multiplier for diameter or strip width.

**Returns** `f32`

### target

```rust
fn target(self) -> Option<Position>
```

Override the lightning destination.

**Returns** [`Option<Position>`](../ae-world/position.md)

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
