---
title: "ae-gem-strategic-camera-client"
description: "A gem with a camera that looks down on the world, as in strategy games."
source: "gems/strategic-camera/client"
generated: true
---

# ae-gem-strategic-camera-client

A camera that looks down on the world, as in strategy games.

| Input | Does |
|---|---|
| Wheel | Zooms towards what is under the pointer |
| W, A, S, D or arrows | Moves, faster from higher up |
| Middle button | Drags the ground |
| Right button | Turns, by moving sideways |
| Q, E | Turns |

```rust
use ae_gem_strategic_camera_client::{StrategicCamera, StrategicCameraGem};
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(ClientGem::default())
    .add_gem(StrategicCameraGem)
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn(StrategicCamera::default());
    });
```

## Network

Nothing here replicates or persists. A camera belongs to one player's screen.

## Structs

| Name | What it is |
|---|---|
| [`MoveCamera`](movecamera.md) | The part of [`Update`](../ae-app/update.md) in which the camera moves. |
| [`Pose`](pose.md) | Where the camera looks, and from where. |
| [`StrategicCamera`](strategiccamera.md) | A camera above the ground. |
| [`StrategicCameraGem`](strategiccameragem.md) | Moves entities with a [`StrategicCamera`](strategiccamera.md) by keyboard and mouse. |
