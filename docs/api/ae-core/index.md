---
title: "ae-core"
description: "Time, logging and other foundations of Astra Engine."
source: "crates/ae-core"
generated: true
---

# ae-core

In games it is `astra_engine::core`.

Foundations of Astra Engine that every other crate may use.

## Owns

The fixed tick clock and logging. World coordinates, tasks and configuration join it in
the milestones that first need them.

## Does not own

Entities, schedules, files, windows, or anything that draws.

## Structs

| Name | What it is |
|---|---|
| [`FixedClock`](fixedclock.md) | Turns elapsed real time into a whole number of ticks. |
| [`TickRate`](tickrate.md) | How many ticks a simulation runs per second. |

## Functions

### init

```rust
fn init() -> bool
```

Writes log records to standard error, filtered by the `AE_LOG` environment variable.

`AE_LOG` takes a level or `target=level` pairs, such as `ae_app=debug,warn`. Without it,
`info` and above are shown. Returns whether this call installed the logger: a program
has one, and the first caller wins.

**Returns** `bool`

### init_with

```rust
fn init_with(tell: impl Fn(Level, &str, String) + Send + Sync + 'static) -> bool
```

Like [`init`](index.md#init), and hands every record that is shown to `tell` too: its level, the module it
is from, and its text. For tools that show records themselves. `tell` runs on the thread that
logs, so it has to be quick, and must not log.

**Parameters**

- `tell`: `impl Fn(Level, &str, String) + Send + Sync + 'static`

**Returns** `bool`
