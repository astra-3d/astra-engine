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

The main window, and the loop that turns the system's events into frames and into [`Input`](../ae-input/input.md).

## Does not own

Drawing. A renderer takes the window from [`MainWindow`](mainwindow.md). What input is belongs to
`ae_input`, which servers have too.

`winit` provides the windows, and `gilrs` the gamepads.

## Structs

| Name | What it is |
|---|---|
| [`MainWindow`](mainwindow.md) | The main window. |
| [`Pace`](pace.md) | Turns the times between the starts of frames into the times between their pictures. |
| [`WindowGem`](windowgem.md) | Opens the main window, collects [`Input`](../ae-input/input.md), and runs frames. |
