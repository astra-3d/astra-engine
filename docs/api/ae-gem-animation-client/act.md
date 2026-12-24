---
title: "Act"
description: "A movement for Animated::animate."
kind: "struct"
package: "ae-gem-animation-client"
source: "gems/animation/client/src/part.rs"
generated: true
---

# Act

```rust
use ae_gem_animation_client::Act;
```

A movement for [`Animated::animate`](animated.md#animate).

```rust
use ae_gem_animation_client::Act;

let blow = Act::once("Attack").speed(1.3).fade(0.08);
```

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Again and again, until something else begins. |
| [`once`](#once) | Once. |
| [`speed`](#speed) | How fast it is. |
| [`fade`](#fade) | How many seconds it takes to go over to it. |

### new

```rust
fn new(motion: impl Into<String>) -> Self
```

Again and again, until something else begins.

**Parameters**

- `motion`: `impl Into<String>`

**Returns** `Self`

### once

```rust
fn once(motion: impl Into<String>) -> Self
```

Once. Then it does again what it did before.

**Parameters**

- `motion`: `impl Into<String>`

**Returns** `Self`

### speed

```rust
fn speed(self, speed: f32) -> Self
```

How fast it is. 2 is twice as fast, and less than 0 is backwards.

**Parameters**

- `speed`: `f32`

**Returns** `Self`

### fade

```rust
fn fade(self, seconds: f32) -> Self
```

How many seconds it takes to go over to it.

**Parameters**

- `seconds`: `f32`

**Returns** `Self`

## Traits

`Clone`, `Debug`, `From`, `PartialEq`
