---
title: "ae-look"
description: "How things are seen, as plain data for Astra Engine: cameras, light and smooth movement."
source: "crates/ae-look"
generated: true
---

# ae-look

In games it is `astra_engine::look`.

How things are to be seen, as plain data.

## Owns

The components that say where the picture is taken from, what shines, what is hidden and what
moves smoothly.

## Does not own

Drawing. The renderer reads these. A server has them too, where they do nothing, so that a
scene and its scripts are the same on both sides.

## Structs

| Name | What it is |
|---|---|
| [`Camera`](camera.md) | Takes the picture, from the place of its [`Transform`](../ae-world/transform.md) along its negative z axis. |
| [`Elsewhere`](elsewhere.md) | On a camera whose picture is taken from somewhere else for now, as by a film. |
| [`Hidden`](hidden.md) | On an entity that is not drawn for now. |
| [`PointLight`](pointlight.md) | A lamp that shines to all sides from the place of its [`Transform`](../ae-world/transform.md). |
| [`Remember`](remember.md) | The part of `FixedLast` in which the renderer remembers where everything is after a tick. |
| [`Smooth`](smooth.md) | Draws an entity between its places in the last two ticks, so that what moves 20 times a second looks smooth at any frame rate. |
| [`SpotLight`](spotlight.md) | A lamp that shines in a cone, along the negative z axis of its [`Transform`](../ae-world/transform.md), as a camera looks. |
| [`Sun`](sun.md) | The light of the sun and the sky. |
| [`Watched`](watched.md) | On an entity of which somebody wants to know whether it is in the picture. |
| [`Watching`](watching.md) | There is a renderer that answers for [`Watched`](watched.md). |
