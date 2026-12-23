---
title: "Gamepad"
description: "A gamepad that is connected."
kind: "struct"
package: "ae-platform"
source: "crates/ae-platform/src/gamepad.rs"
generated: true
---

# Gamepad

```rust
use astra_engine_client::prelude::*;
```

A gamepad that is connected. Buttons are named by their place, so
`South` is A on an Xbox gamepad and the cross on a PlayStation one.

## Functions

| Name | What it does |
|---|---|
| [`button`](#button) | Whether a button is held. |
| [`button_just_pressed`](#button_just_pressed) | Whether a button was just pressed. |
| [`pressure`](#pressure) | How far a button is pressed, from 0 to 1. |
| [`left_stick`](#left_stick) | The left stick: right and up are 1, left and down are -1. |
| [`right_stick`](#right_stick) | The right stick, like the left one. |

### button

```rust
fn button(&self, button: Button) -> bool
```

Whether a button is held.

**Parameters**

- `button`: `Button`

**Returns** `bool`

### button_just_pressed

```rust
fn button_just_pressed(&self, button: Button) -> bool
```

Whether a button was just pressed.

**Parameters**

- `button`: `Button`

**Returns** `bool`

### pressure

```rust
fn pressure(&self, button: Button) -> f32
```

How far a button is pressed, from 0 to 1. The triggers are
`LeftTrigger2` and `RightTrigger2`.

**Parameters**

- `button`: `Button`

**Returns** `f32`

### left_stick

```rust
fn left_stick(&self) -> [f32; 2]
```

The left stick: right and up are 1, left and down are -1. It is 0 near the middle.

**Returns** `[f32; 2]`

### right_stick

```rust
fn right_stick(&self) -> [f32; 2]
```

The right stick, like the left one.

**Returns** `[f32; 2]`

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
