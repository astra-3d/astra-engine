---
title: "Input"
description: "The keyboard, mouse and gamepads in this frame."
kind: "resource"
package: "ae-platform"
source: "crates/ae-platform/src/input.rs"
generated: true
---

# Input

```rust
use astra_engine_client::prelude::*;
```

The keyboard, mouse and gamepads in this frame.

"Just" means since the previous frame, so read those in
[`Update`](../ae-app/update.md): a tick can miss a frame or run several times in one.

## Functions

| Name | What it does |
|---|---|
| [`key`](#key) | Whether a key is held. |
| [`key_just_pressed`](#key_just_pressed) | Whether a key was just pressed. |
| [`key_just_released`](#key_just_released) | Whether a key was just let go. |
| [`button`](#button) | Whether a mouse button is held. |
| [`button_just_pressed`](#button_just_pressed) | Whether a mouse button was just pressed. |
| [`button_just_released`](#button_just_released) | Whether a mouse button was just let go. |
| [`is_covered`](#is_covered) | Whether the pointer is over a button or a panel of the game, so that a click is not meant for what is behind it. |
| [`set_covered`](#set_covered) | Says whether something of the interface is under the pointer. |
| [`view_size`](#view_size) | Width and height of what the player sees, in the same pixels as the [`pointer`](input.md#pointer). |
| [`pointer`](#pointer) | Where the pointer is, in physical pixels from the top left, if it is in the window. |
| [`motion`](#motion) | How far the mouse has just moved. |
| [`scroll`](#scroll) | How far the wheel or touchpad has just scrolled, in lines. |
| [`gamepad`](#gamepad) | The gamepad at a place, counted from 0. |
| [`gamepads`](#gamepads) | All connected gamepads. |
| [`set_key`](#set_key) | Presses or releases a key. |
| [`set_button`](#set_button) | Presses or releases a mouse button, like [`set_key`](input.md#set_key). |
| [`set_view_size`](#set_view_size) | Says how large the picture is, like [`set_key`](input.md#set_key). |
| [`set_pointer`](#set_pointer) | Says where the pointer is, like [`set_key`](input.md#set_key). |
| [`add_motion`](#add_motion) | Moves the mouse, like [`set_key`](input.md#set_key). |
| [`add_scroll`](#add_scroll) | Turns the wheel, like [`set_key`](input.md#set_key). |
| [`release_all`](#release_all) | Lets go of everything. |
| [`end_frame`](#end_frame) | Forgets what has "just" happened. |

### key

```rust
fn key(&self, key: KeyCode) -> bool
```

Whether a key is held. Keys are named by their place on a US keyboard, so controls
such as WASD stay in place on every layout.

**Parameters**

- `key`: `KeyCode`

**Returns** `bool`

### key_just_pressed

```rust
fn key_just_pressed(&self, key: KeyCode) -> bool
```

Whether a key was just pressed. Holding it does not repeat.

**Parameters**

- `key`: `KeyCode`

**Returns** `bool`

### key_just_released

```rust
fn key_just_released(&self, key: KeyCode) -> bool
```

Whether a key was just let go.

**Parameters**

- `key`: `KeyCode`

**Returns** `bool`

### button

```rust
fn button(&self, button: MouseButton) -> bool
```

Whether a mouse button is held.

**Parameters**

- `button`: `MouseButton`

**Returns** `bool`

### button_just_pressed

```rust
fn button_just_pressed(&self, button: MouseButton) -> bool
```

Whether a mouse button was just pressed.

**Parameters**

- `button`: `MouseButton`

**Returns** `bool`

### button_just_released

```rust
fn button_just_released(&self, button: MouseButton) -> bool
```

Whether a mouse button was just let go.

**Parameters**

- `button`: `MouseButton`

**Returns** `bool`

### is_covered

```rust
fn is_covered(&self) -> bool
```

Whether the pointer is over a button or a panel of the game, so that a click is not meant
for what is behind it.

**Returns** `bool`

### set_covered

```rust
fn set_covered(&mut self, covered: bool)
```

Says whether something of the interface is under the pointer.

**Parameters**

- `covered`: `bool`

### view_size

```rust
fn view_size(&self) -> [u32; 2]
```

Width and height of what the player sees, in the same pixels as the
[`pointer`](input.md#pointer). Both are 0 as long as there is no picture.

**Returns** `[u32; 2]`

### pointer

```rust
fn pointer(&self) -> Option<[f32; 2]>
```

Where the pointer is, in physical pixels from the top left, if it is in the window.

**Returns** `Option<[f32; 2]>`

### motion

```rust
fn motion(&self) -> [f32; 2]
```

How far the mouse has just moved. Not limited by the edge of the screen.

**Returns** `[f32; 2]`

### scroll

```rust
fn scroll(&self) -> [f32; 2]
```

How far the wheel or touchpad has just scrolled, in lines.

**Returns** `[f32; 2]`

### gamepad

```rust
fn gamepad(&self, place: usize) -> Option<&Gamepad>
```

The gamepad at a place, counted from 0. It keeps its place while it is connected.

**Parameters**

- `place`: `usize`

**Returns** [`Option<&Gamepad>`](gamepad.md)

### gamepads

```rust
fn gamepads(&self) -> impl Iterator<Item = &Gamepad>
```

All connected gamepads.

**Returns** [`impl Iterator<Item = &Gamepad>`](gamepad.md)

### set_key

```rust
fn set_key(&mut self, key: KeyCode, pressed: bool)
```

Presses or releases a key. The window does this by itself; this is for programs that
show a game inside of something else, and for tests.

**Parameters**

- `key`: `KeyCode`
- `pressed`: `bool`

### set_button

```rust
fn set_button(&mut self, button: MouseButton, pressed: bool)
```

Presses or releases a mouse button, like [`set_key`](input.md#set_key).

**Parameters**

- `button`: `MouseButton`
- `pressed`: `bool`

### set_view_size

```rust
fn set_view_size(&mut self, size: [u32; 2])
```

Says how large the picture is, like [`set_key`](input.md#set_key).

**Parameters**

- `size`: `[u32; 2]`

### set_pointer

```rust
fn set_pointer(&mut self, pointer: Option<[f32; 2]>)
```

Says where the pointer is, like [`set_key`](input.md#set_key).

**Parameters**

- `pointer`: `Option<[f32; 2]>`

### add_motion

```rust
fn add_motion(&mut self, [x, y]: [f32; 2])
```

Moves the mouse, like [`set_key`](input.md#set_key).

**Parameters**

- `[x, y]`: `[f32; 2]`

### add_scroll

```rust
fn add_scroll(&mut self, [x, y]: [f32; 2])
```

Turns the wheel, like [`set_key`](input.md#set_key).

**Parameters**

- `[x, y]`: `[f32; 2]`

### release_all

```rust
fn release_all(&mut self)
```

Lets go of everything. A window without focus is not told about released keys.

### end_frame

```rust
fn end_frame(&mut self)
```

Forgets what has "just" happened. Whoever feeds the input calls it after each frame.

## Traits

`Component`, `Debug`, `Default`, `Resource`
