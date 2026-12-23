---
title: "FixedClock"
description: "Turns elapsed real time into a whole number of ticks."
kind: "struct"
package: "ae-core"
source: "crates/ae-core/src/time.rs"
generated: true
---

# FixedClock

```rust
use astra_engine::core::FixedClock;
```

Turns elapsed real time into a whole number of ticks.

After a stall it runs at most [`MAX_CATCH_UP`](fixedclock.md#max_catch_up) ticks at once and
drops the rest. Without the limit, a server that is too slow would owe more ticks after
each step than before it and never recover.

## Constants

### MAX_CATCH_UP

```rust
const MAX_CATCH_UP: u32 = 5;
```

The most ticks one call to [`advance`](fixedclock.md#advance) returns.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A clock that owes nothing yet. |
| [`advance`](#advance) | Adds elapsed time and returns how many ticks to run now. |
| [`until_next`](#until_next) | Time until the next tick is due. |
| [`fraction`](#fraction) | How far real time is between the last tick and the next, from 0 up to 1. |
| [`dropped`](#dropped) | Ticks given up because the simulation could not keep up. |

### new

```rust
const fn new(rate: TickRate) -> Self
```

A clock that owes nothing yet.

**Parameters**

- `rate`: [`TickRate`](tickrate.md)

**Returns** `Self`

### advance

```rust
fn advance(&mut self, elapsed: Duration) -> u32
```

Adds elapsed time and returns how many ticks to run now.

**Parameters**

- `elapsed`: `Duration`

**Returns** `u32`

### until_next

```rust
fn until_next(&self) -> Duration
```

Time until the next tick is due.

**Returns** `Duration`

### fraction

```rust
fn fraction(&self) -> f32
```

How far real time is between the last tick and the next, from 0 up to 1. Drawing
blends the last two ticks by this.

**Returns** `f32`

### dropped

```rust
fn dropped(&self) -> u64
```

Ticks given up because the simulation could not keep up.

**Returns** `u64`

## Traits

`Clone`, `Debug`
