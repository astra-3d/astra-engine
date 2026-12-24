---
title: "ae-gem-vfx-client"
description: "Live Astra VFX effects in Astra Engine."
source: "gems/vfx/client"
generated: true
---

# ae-gem-vfx-client

Plays a checked Astra VFX effect in the HDR scene.

## Owns

Live asset limits, the connection to the game clock and the scene pass.

## Does not own

The document format, particle motion, trail history or lightning generation.

## Network

Replicated effects use the server clock and seed. Simulation stays local.

## Structs

| Name | What it is |
|---|---|
| [`Effect`](effect.md) | An effect at the place of an entity, which it follows. |
| [`EffectFiles`](effectfiles.md) | The effects of the project, by their paths in it, such as `effects/embers.avfx`. |
| [`VfxAsset`](vfxasset.md) | One checked effect. |
| [`VfxAssets`](vfxassets.md) | A bounded set of effects loaded before render startup. |
| [`VfxBudget`](vfxbudget.md) | Soft limits for the submitted scene. |
| [`VfxGround`](vfxground.md) | Install before render startup. |
| [`VfxLights`](vfxlights.md) | Local fill lights for effects that use [scene light](vfxasset.md#lit). |
| [`VfxStats`](vfxstats.md) | Frame counters. |
| [`VfxViewGem`](vfxviewgem.md) | Add after choosing a scene renderer. |
| [`VfxViewport`](vfxviewport.md) | Override the window dimensions for off-screen playback. |

## Traits

| Name | What it is |
|---|---|
| [`Effective`](effective.md) | Effects for [`Me`](../ae-script/me.md). |

## Functions

### submit_simulation

```rust
fn submit_simulation(world: &World)
```

Finish simulation after running Render without recording the graph.
Normal frames submit it with the draw. This does not wait for the GPU.

**Parameters**

- `world`: `&World`

## Constants

### EFFECT

```rust
const EFFECT: &str = "effect";
```

The key of the part for effects.
