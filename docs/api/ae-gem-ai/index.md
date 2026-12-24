---
title: "ae-gem-ai"
description: "A gem for characters that notice, remember, decide and work together, on servers too."
source: "gems/ai/shared"
generated: true
---

# ae-gem-ai

Characters that notice, remember, decide and work together.

Give somebody [`Senses`](senses.md) and a [`Side`](side.md), and [`Memory`](memory.md) fills with what they see and hear of
others. Scripts ask with [`Aware`](aware.md), or [`AwareOne`](awareone.md) in a crowd.

## Network

Nothing replicates or persists. The server decides, and clients see what characters do.

## Structs

| Name | What it is |
|---|---|
| [`AiGem`](aigem.md) | Lets characters notice each other and decide what to do. |
| [`Forgotten`](forgotten.md) | Said to the scripts of somebody who has forgotten an enemy that it was sure of. |
| [`Known`](known.md) | What somebody knows about another one. |
| [`Memory`](memory.md) | What somebody with [`Senses`](senses.md) knows about others. |
| [`Noise`](noise.md) | Something that can be heard. |
| [`Noises`](noises.md) | The noises of this tick. |
| [`Noticed`](noticed.md) | Said to the scripts of somebody who is now sure of an enemy. |
| [`Sense`](sense.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which everybody looks around. |
| [`Senses`](senses.md) | What somebody can see and hear. |
| [`Side`](side.md) | On whose side somebody is. |

## Enums

| Name | What it is |
|---|---|
| [`How`](how.md) | How somebody was noticed last. |

## Traits

| Name | What it is |
|---|---|
| [`Aware`](aware.md) | Noticing others, for [`Me`](../ae-script/me.md). |
| [`AwareOne`](awareone.md) | The same for [`One`](../ae-script/one.md) of a crowd. |

## Constants

### SENSES

```rust
const SENSES: &str = "senses";
```

The key of the part that lets an object see and hear.

### SIDE

```rust
const SIDE: &str = "side";
```

The key of the part that says on whose side an object is.
