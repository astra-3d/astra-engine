---
title: "ae-input"
description: "What the player presses and moves, as plain data for Astra Engine."
source: "crates/ae-input"
generated: true
---

# ae-input

In games it is `astra_engine::input`.

What the player presses and moves.

## Owns

[`Input`](input.md), the state of keyboard, mouse and gamepads, and the names of keys and buttons.

## Does not own

Devices. A window fills [`Input`](input.md) in, and so can a program that shows a game inside of
something else, or a test. On a server it stays empty, so that scripts run there too.

## Structs

| Name | What it is |
|---|---|
| [`Gamepad`](gamepad.md) | A gamepad that is connected. |
| [`Input`](input.md) | The keyboard, mouse and gamepads in this frame. |

## Enums

| Name | What it is |
|---|---|
| [`GamepadButton`](gamepadbutton.md) | A button of a gamepad, named by its place. |
| [`KeyCode`](keycode.md) | A key, named by its place on a US keyboard. |
| [`MouseButton`](mousebutton.md) | A button of the mouse. |
| [`Stride`](stride.md) | How far a key moves or deletes in a text. |
| [`Typed`](typed.md) | Something that was typed, for fields with text. |
