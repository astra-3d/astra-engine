---
title: "Gamepad"
description: "A gamepad that is connected."
kind: "struct"
package: "ae-input"
source: "crates/ae-input/src/gamepad.rs"
generated: true
---

# Gamepad

```rust
use astra_engine::prelude::*;
```

A gamepad that is connected. Buttons are named by their place, so
[`South`](gamepadbutton.md#south) is A on an Xbox gamepad and the cross on a PlayStation one.

## Functions

| Name | What it does |
|---|---|
| [`button`](#button) | Whether a button is held. |
| [`button_just_pressed`](#button_just_pressed) | Whether a button was just pressed. |
| [`pressure`](#pressure) | How far a button is pressed, from 0 to 1. |
| [`left_stick`](#left_stick) | The left stick: right and up are 1, left and down are -1. |
| [`right_stick`](#right_stick) | The right stick, like the left one. |
| [`set_button`](#set_button) | Presses or releases a button. |
| [`set_pressure`](#set_pressure) | Says how far a button is pressed, like [`set_button`](gamepad.md#set_button). |
| [`set_left_stick`](#set_left_stick) | Moves the left stick, like [`set_button`](gamepad.md#set_button). |
| [`set_right_stick`](#set_right_stick) | Moves the right stick, like [`set_button`](gamepad.md#set_button). |

### button

```rust
fn button(&self, button: GamepadButton) -> bool
```

Whether a button is held.

**Parameters**

- `button`: [`GamepadButton`](gamepadbutton.md)

**Returns** `bool`

### button_just_pressed

```rust
fn button_just_pressed(&self, button: GamepadButton) -> bool
```

Whether a button was just pressed.

**Parameters**

- `button`: [`GamepadButton`](gamepadbutton.md)

**Returns** `bool`

### pressure

```rust
fn pressure(&self, button: GamepadButton) -> f32
```

How far a button is pressed, from 0 to 1. The triggers are
[`LeftTrigger2`](gamepadbutton.md#lefttrigger2) and
[`RightTrigger2`](gamepadbutton.md#righttrigger2).

**Parameters**

- `button`: [`GamepadButton`](gamepadbutton.md)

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

### set_button

```rust
fn set_button(&mut self, button: GamepadButton, pressed: bool)
```

Presses or releases a button. The window does this by itself; this is for programs that
have gamepads from elsewhere, and for tests.

**Parameters**

- `button`: [`GamepadButton`](gamepadbutton.md)
- `pressed`: `bool`

### set_pressure

```rust
fn set_pressure(&mut self, button: GamepadButton, pressure: f32)
```

Says how far a button is pressed, like [`set_button`](gamepad.md#set_button).

**Parameters**

- `button`: [`GamepadButton`](gamepadbutton.md)
- `pressure`: `f32`

### set_left_stick

```rust
fn set_left_stick(&mut self, stick: [f32; 2])
```

Moves the left stick, like [`set_button`](gamepad.md#set_button).

**Parameters**

- `stick`: `[f32; 2]`

### set_right_stick

```rust
fn set_right_stick(&mut self, stick: [f32; 2])
```

Moves the right stick, like [`set_button`](gamepad.md#set_button).

**Parameters**

- `stick`: `[f32; 2]`

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
