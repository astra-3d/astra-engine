---
title: "ae-app"
description: "The application, gems, schedules and headless runner of Astra Engine."
source: "crates/ae-app"
generated: true
---

# ae-app

In games it is `astra_engine::app`.

The application: gems, schedules, the fixed tick and the headless runner.

## Owns

[`App`](app.md), the [`Gem`](gem.md) contract, the engine's [schedules](startup.md), and the loop that
turns real time into ticks.

## Does not own

Features. Whatever is not needed by both a server and a client is a gem.

```rust
use ae_app::{App, Gem, GemInfo, FixedUpdate, gem_info};
use ae_ecs::prelude::*;

#[derive(Resource, Default)]
struct Score(u32);

struct ScoreGem;

impl Gem for ScoreGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.init_resource::<Score>()
            .add_systems(FixedUpdate, |mut score: ResMut<Score>| score.0 += 1);
    }
}

let mut app = App::new();
app.add_gem(ScoreGem);
app.run_ticks(3).unwrap();
assert_eq!(app.world().resource::<Score>().0, 3);
```

## Structs

| Name | What it is |
|---|---|
| [`App`](app.md) | One world, the systems that run in it, and the gems both came from. |
| [`ExitRequest`](exitrequest.md) | Lets a system end the application after the current tick. |
| [`FixedLast`](fixedlast.md) | Runs at the end of every tick, for systems that record what the tick did. |
| [`FixedUpdate`](fixedupdate.md) | Runs every tick, at the application's [`TickRate`](../ae-core/tickrate.md). |
| [`FrameTime`](frametime.md) | The frame that is running. |
| [`GameSpeed`](gamespeed.md) | How fast the time of the game goes: 1 is as usual, 0.5 is slow motion, and at 0 there are no ticks at all. |
| [`GemErrors`](gemerrors.md) | What is wrong with a project's list of gems. |
| [`GemInfo`](geminfo.md) | The name and version of a gem. |
| [`GemTimes`](gemtimes.md) | The time spent in the systems of each gem since the application started. |
| [`Leave`](leave.md) | Runs once when an application that [runs](app.md#run) ends, however that came. |
| [`Render`](render.md) | Runs every frame after [`Update`](update.md), and draws. |
| [`Requirements`](requirements.md) | The gems that a gem cannot work without. |
| [`Resume`](resume.md) | Runs when the game goes on after [`Suspend`](suspend.md). |
| [`Startup`](startup.md) | Runs once, before the first tick. |
| [`Suspend`](suspend.md) | Runs when the game is held from outside and gets no frames for a while, as when somebody pauses it in the editor. |
| [`TickAge`](tickage.md) | How long before the end of the real time that has passed the running tick was due. |
| [`TickPace`](tickpace.md) | How fast real time goes on for this application, for clients that have to stay in step with a server. |
| [`TickStats`](tickstats.md) | How well the application keeps up. |
| [`TickTime`](ticktime.md) | The tick that is running. |
| [`Update`](update.md) | Runs every frame, after the ticks that were due. |

## Enums

| Name | What it is |
|---|---|
| [`AppExit`](appexit.md) | How an application ended. |

## Traits

| Name | What it is |
|---|---|
| [`Gem`](gem.md) | A package that adds a feature to a project. |

## Macros

### gem_info

The [`GemInfo`](geminfo.md) of the crate that calls it, from its `Cargo.toml`.
