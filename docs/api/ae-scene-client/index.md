---
title: "ae-scene-client"
description: "Draws the shapes and models of the scenes of Astra Engine."
source: "crates/ae-scene-client"
generated: true
---

# ae-scene-client

Draws the scenes of `ae_scene`.

## Owns

The meshes of shapes and models. Everything else about a scene is in `ae_scene`, which a server
uses alone.

## Structs

| Name | What it is |
|---|---|
| [`Meshes`](meshes.md) | The meshes that the shapes of a scene use. |
| [`SceneFileGem`](scenefilegem.md) | Lets an application use scene files, shows one when it starts, and draws its shapes. |
