---
title: "ae-gem-vfx"
description: "Live Astra VFX effects in Astra Engine."
source: "gems/vfx/shared"
generated: true
---

# ae-gem-vfx

A cosmetic effect requested by the game.

## Owns

The identity, origin and start tick of a live effect.

## Does not own

Files, simulation, drawing or gameplay decisions.

## Network

The optional network module replicates a fixed start, seed and parameters.
No particles, previous frames or persistent state travel with it.

## Structs

| Name | What it is |
|---|---|
| [`Attachment`](attachment.md) | A socket in metres from the entity origin, before rotation. |
| [`Controls`](controls.md) | The settings belong to the handle generation that installed them. |
| [`EffectEnded`](effectended.md) | What scripts hear when an effect that is attached to their object has played to its end. |
| [`EffectId`](effectid.md) | A name in the game's asset list, never a file path. |
| [`Handle`](handle.md) | A slot and its generation. |
| [`Parameters`](parameters.md) | Effects use their file values unless overridden. |
| [`Playback`](playback.md) | The game can play one primary effect and many independent effects. |
| [`Rule`](rule.md) | Both sides choose priority and expiry from game data. |
| [`Start`](start.md) | A request for a single effect at a fixed position. |
| [`VfxGem`](vfxgem.md) | Adds bounded playback to this region. |

## Enums

| Name | What it is |
|---|---|
| [`Space`](space.md) | How the emitter follows an entity. |
| [`Value`](value.md) | A typed value for a named parameter. |

## Functions

### install

```rust
fn install(app: &mut App, rules: &[Rule]) -> bool
```

Install on both sides with WorldGem, ReplicationGem and VfxGem.
Reject duplicate IDs and invalid lifetimes before registering anything.
Bump the game's protocol version when changing the rules or assets.

**Parameters**

- `app`: [`&mut App`](../ae-app/app.md)
- `rules`: [`&[Rule]`](rule.md)

**Returns** `bool`

### start

```rust
fn start(
    world: &mut World,
    sender: Option<PlayerId>,
    id: EffectId,
    at: Position,
    seed: u32,
    params: Parameters,
) -> Option<Entity>
```

Start a stationary effect after the game authorizes an action. Pass the
authenticated player for any player action. Reserve None for world events.
Despawn the returned server entity to stop early. Its start is immutable.

**Parameters**

- `world`: `&mut World`
- `sender`: [`Option<PlayerId>`](../ae-gem-net/playerid.md)
- `id`: [`EffectId`](effectid.md)
- `at`: [`Position`](../ae-world/position.md)
- `seed`: `u32`
- `params`: [`Parameters`](parameters.md)

**Returns** `Option<Entity>`

## Constants

### CAPACITY

```rust
const CAPACITY: usize = 1024;
```

Maximum number of effects in a region, including the primary slot.

### MAX_ACTIVE

```rust
const MAX_ACTIVE: usize = _;
```

The primary playback slot is always local.
