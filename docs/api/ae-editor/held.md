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

The pointer is pressed there, or goes on.

**Parameters**

- `touch`: [`Touch`](touch.md)

## What it has

| Name | What it does |
|---|---|
| [`core`](#core) | The part of its radius in which it has all its strength. |
| [`trail`](#trail) | Where a stroke has gone that is only done when it ends, such as a road, and how far to each side it reaches, in metres. |
| [`rest`](#rest) | The pointer is released, so the stroke is over. |
| [`is_for_ground`](#is_for_ground) | It only touches ground that is not a mesh, such as land, and goes through things on it. |
| [`stays`](#stays) | A stroke stays on the object where it began, and goes through others. |
| [`goes_on`](#goes_on) | It goes on touching the place under the pointer while that is pressed and rests, as spray does. |
| [`resize`](#resize) | The keys `[` and `]` make it smaller and larger. |
| [`step`](#step) | Takes its last work back, or does it again. |

### core

```rust
fn core(&self) -> f32
```

The part of its radius in which it has all its strength. 0 and 1 show no line for it.

**Returns** `f32`

### trail

```rust
fn trail(&self) -> Option<(Vec<Vec3>, f32)>
```

Where a stroke has gone that is only done when it ends, such as a road, and how far to
each side it reaches, in metres.

**Returns** `Option<(Vec<Vec3>, f32)>`

### rest

```rust
fn rest(&self)
```

The pointer is released, so the stroke is over.

### is_for_ground

```rust
fn is_for_ground(&self) -> bool
```

It only touches ground that is not a mesh, such as land, and goes through things on it.

**Returns** `bool`

### stays

```rust
fn stays(&self) -> bool
```

A stroke stays on the object where it began, and goes through others.

**Returns** `bool`

### goes_on

```rust
fn goes_on(&self) -> bool
```

It goes on touching the place under the pointer while that is pressed and rests, as spray
does. It is asked about 25 times in a second.

**Returns** `bool`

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
