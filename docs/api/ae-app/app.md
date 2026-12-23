---
title: "App"
description: "One world, the systems that run in it, and the gems both came from."
kind: "struct"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# App

```rust
use astra_engine::prelude::*;
```

One world, the systems that run in it, and the gems both came from.

Gems are built when the application first runs, or by [`build`](app.md#build).

A schedule runs its systems one after another. With little work in a world, handing
systems to threads costs more than it saves; `benches/tick.rs` has the figures. A single
system can still spread over threads with `par_iter`.

## Constants

### EXIT_AFTER_TICKS

```rust
const EXIT_AFTER_TICKS: &'static str = "AE_EXIT_AFTER_TICKS";
```

The environment variable that ends [`run`](app.md#run) after a number of ticks.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | An application with no gems, at the default [`TickRate`](../ae-core/tickrate.md). |
| [`add_gem`](#add_gem) | Adds a gem. |
| [`add_systems`](#add_systems) | Adds systems to a schedule, creating the schedule if it is new. |
| [`configure_sets`](#configure_sets) | Orders system sets in a schedule, or gives them conditions. |
| [`init_resource`](#init_resource) | Adds a resource with its default value, unless it is present. |
| [`insert_resource`](#insert_resource) | Adds a resource, replacing one of the same type. |
| [`set_tick_rate`](#set_tick_rate) | Sets how many ticks run per second. |
| [`set_runner`](#set_runner) | Replaces the loop that [`run`](app.md#run) uses. |
| [`time_gems`](#time_gems) | Turns the measuring of [`GemTimes`](gemtimes.md) on or off. |
| [`world`](#world) | The world. |
| [`world_mut`](#world_mut) | The world, to change it. |
| [`gems`](#gems) | The gems in the order they were built; empty before that. |
| [`build`](#build) | Builds the gems. |
| [`run_ticks`](#run_ticks) | Runs a number of ticks as fast as possible, stopping early if a system asks to exit. |
| [`run`](#run) | Runs in real time until a system asks to exit through [`ExitRequest`](exitrequest.md). |
| [`frame`](#frame) | Runs one frame: the ticks that are due after `elapsed` real time, then [`Update`](update.md) and [`Render`](render.md). |
| [`advance`](#advance) | Runs the ticks that are due after `elapsed` real time, and nothing else. |
| [`until_next_tick`](#until_next_tick) | Real time until the next tick is due, as of the last [`advance`](app.md#advance). |

### new

```rust
fn new() -> Self
```

An application with no gems, at the default [`TickRate`](../ae-core/tickrate.md).

**Returns** `Self`

### add_gem

```rust
fn add_gem<G: Gem>(&mut self, gem: G) -> &mut Self
```

Adds a gem. The order of adding does not matter.

#### Panics

If the application is already built.

**Parameters**

- `gem`: `G`

**Returns** `&mut Self`

### add_systems

```rust
fn add_systems<M>(
    &mut self,
    schedule: impl ScheduleLabel,
    systems: impl IntoScheduleConfigs<ScheduleSystem, M>,
) -> &mut Self
```

Adds systems to a schedule, creating the schedule if it is new.

**Parameters**

- `schedule`: `impl ScheduleLabel`
- `systems`: `impl IntoScheduleConfigs<ScheduleSystem, M>`

**Returns** `&mut Self`

### configure_sets

```rust
fn configure_sets<M>(
    &mut self,
    schedule: impl ScheduleLabel,
    sets: impl IntoScheduleConfigs<InternedSystemSet, M>,
) -> &mut Self
```

Orders system sets in a schedule, or gives them conditions.

**Parameters**

- `schedule`: `impl ScheduleLabel`
- `sets`: `impl IntoScheduleConfigs<InternedSystemSet, M>`

**Returns** `&mut Self`

### init_resource

```rust
fn init_resource<R: Resource + FromWorld>(&mut self) -> &mut Self
```

Adds a resource with its default value, unless it is present.

**Returns** `&mut Self`

### insert_resource

```rust
fn insert_resource<R: Resource>(&mut self, resource: R) -> &mut Self
```

Adds a resource, replacing one of the same type.

**Parameters**

- `resource`: `R`

**Returns** `&mut Self`

### set_tick_rate

```rust
fn set_tick_rate(&mut self, rate: TickRate) -> &mut Self
```

Sets how many ticks run per second.

**Parameters**

- `rate`: [`TickRate`](../ae-core/tickrate.md)

**Returns** `&mut Self`

### set_runner

```rust
fn set_runner(
    &mut self,
    runner: impl FnOnce(&mut App) -> AppExit + Send + Sync + 'static,
) -> &mut Self
```

Replaces the loop that [`run`](app.md#run) uses. A gem that opens a window does this,
because the system's event loop has to be in charge. The runner calls
[`frame`](app.md#frame). The last one set wins.

**Parameters**

- `runner`: [`impl FnOnce(&mut App) -> AppExit + Send + Sync + 'static`](app.md)

**Returns** `&mut Self`

### time_gems

```rust
fn time_gems(&mut self, on: bool) -> &mut Self
```

Turns the measuring of [`GemTimes`](gemtimes.md) on or off. It is on in debug
builds. When off, systems run exactly as they were added.

Takes effect when the application is built.

**Parameters**

- `on`: `bool`

**Returns** `&mut Self`

### world

```rust
fn world(&self) -> &World
```

The world.

**Returns** `&World`

### world_mut

```rust
fn world_mut(&mut self) -> &mut World
```

The world, to change it.

**Returns** `&mut World`

### gems

```rust
fn gems(&self) -> &[GemInfo]
```

The gems in the order they were built; empty before that.

**Returns** [`&[GemInfo]`](geminfo.md)

### build

```rust
fn build(&mut self) -> Result<(), GemErrors>
```

Builds the gems. Running the application does this first, so call it only to
inspect the result. Does nothing the second time.

#### Errors

Reports everything that is wrong with the list of gems. The application cannot be
used after that.

**Returns** [`Result<(), GemErrors>`](gemerrors.md)

### run_ticks

```rust
fn run_ticks(&mut self, ticks: u64) -> Result<Option<AppExit>, GemErrors>
```

Runs a number of ticks as fast as possible, stopping early if a system asks to exit.
For tests, benchmarks and tools.

#### Errors

Fails like [`build`](app.md#build).

**Parameters**

- `ticks`: `u64`

**Returns** [`Result<Option<AppExit>, GemErrors>`](appexit.md)

### run

```rust
fn run(&mut self) -> AppExit
```

Runs in real time until a system asks to exit through [`ExitRequest`](exitrequest.md). Without a
gem that sets a runner there is no window, and only ticks run.

Problems with the gems are printed and end the application with an error. The
environment variable `AE_EXIT_AFTER_TICKS` ends it after that many ticks, for smoke
tests and measurements.

**Returns** [`AppExit`](appexit.md)

### frame

```rust
fn frame(&mut self, elapsed: Duration) -> Option<AppExit>
```

Runs one frame: the ticks that are due after `elapsed` real time, then [`Update`](update.md)
and [`Render`](render.md). Returns the exit once a system has asked for it. For runners.

#### Panics

If the application has not started. Runners are only called after that.

**Parameters**

- `elapsed`: `Duration`

**Returns** [`Option<AppExit>`](appexit.md)

### advance

```rust
fn advance(&mut self, elapsed: Duration) -> Option<AppExit>
```

Runs the ticks that are due after `elapsed` real time, and nothing else. Returns the
exit once a system has asked for it. For programs that run several applications.

#### Panics

If the application has not started, which `run_ticks(0)` does.

**Parameters**

- `elapsed`: `Duration`

**Returns** [`Option<AppExit>`](appexit.md)

### until_next_tick

```rust
fn until_next_tick(&self) -> Duration
```

Real time until the next tick is due, as of the last [`advance`](app.md#advance).

**Returns** `Duration`

## Traits

`Default`
