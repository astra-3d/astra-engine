---
title: "Held"
description: "Something that works on the scene where the pointer goes, in place of selecting."
kind: "trait"
package: "ae-editor"
source: "crates/ae-editor/src/held.rs"
generated: true
---

# Held

```rust
use ae_editor::Held;
```

Something that works on the scene where the pointer goes, in place of selecting. See
[`Desk::hold`](desk.md#hold).

## What it needs

### mark

```rust
fn mark(&self) -> (f32, Color)
```

How large it is, in metres, and the colour of the ring that shows that. It is followed.

**Returns** `(f32, Color)`

### touch

```rust
fn touch(&self, touch: Touch)
```

The pointer is pressed there, or goes on. A stroke stays on the object where it began.

**Parameters**

- `touch`: [`Touch`](touch.md)

## What it has

### rest

```rust
fn rest(&self)
```

The pointer is released, so the stroke is over.

### resize

```rust
fn resize(&self, _times: f32)
```

The keys `[` and `]` make it smaller and larger.

**Parameters**

- `_times`: `f32`

### step

```rust
fn step(&self, _is_back: bool) -> bool
```

Takes its last work back, or does it again. If there is none, the scene goes a step back.

**Parameters**

- `_is_back`: `bool`

**Returns** `bool`
