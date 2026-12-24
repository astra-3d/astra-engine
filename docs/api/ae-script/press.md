---
title: "Press"
description: "Something that a player can press or push."
kind: "enum"
package: "ae-script"
source: "crates/ae-script/src/controls.rs"
generated: true
---

# Press

```rust
use astra_engine::script::Press;
```

Something that a player can press or push.

## Variants

### Key

A key, by its place on a US keyboard.

- [`KeyCode`](../ae-input/keycode.md)

### Mouse

A button of the mouse.

- [`MouseButton`](../ae-input/mousebutton.md)

### Pad

A button of any gamepad, by its place.

- [`GamepadButton`](../ae-input/gamepadbutton.md)

### Stick

A stick of any gamepad, in one direction.

- [`Stick`](stick.md)

## Functions

### all

```rust
fn all() -> impl Iterator<Item = Self>
```

Everything that there is.

**Returns** `impl Iterator<Item = Self>`

### is_pad

```rust
fn is_pad(self) -> bool
```

Whether it is on a gamepad.

**Returns** `bool`

## Traits

`Clone`, `Copy`, `Debug`, `Display`, `Eq`, `Hash`, `PartialEq`, `Serialize`
