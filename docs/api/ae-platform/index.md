---
title: "ae-platform"
description: "Windows and input of Astra Engine."
source: "crates/ae-platform"
generated: true
---

# ae-platform

In games it is `astra_engine_client::platform`.

Windows and input.

## Owns

The main window, the state of keyboard, mouse and gamepads, and the loop that turns the system's
events into frames.

## Does not own

Drawing. A renderer takes the window from [`MainWindow`](mainwindow.md).

`winit` provides the windows. `KeyCode` and `MouseButton` are its types. `gilrs` provides
the gamepads and `GamepadButton`.

## Structs

| Name | What it is |
|---|---|
| [`Gamepad`](gamepad.md) | A gamepad that is connected. |
| [`Input`](input.md) | The keyboard, mouse and gamepads in this frame. |
| [`MainWindow`](mainwindow.md) | The main window. |
| [`Pace`](pace.md) | Turns the times between the starts of frames into the times between their pictures. |
| [`WindowGem`](windowgem.md) | Opens the main window, collects [`Input`](input.md), and runs frames. |

## Enums

| Name | What it is |
|---|---|
| [`Stride`](stride.md) | How far a key moves or deletes in a text. |
| [`Typed`](typed.md) | Something that was typed, for fields with text. |
