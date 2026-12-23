---
title: "TickRate"
description: "How many ticks a simulation runs per second."
kind: "struct"
package: "ae-core"
source: "crates/ae-core/src/time.rs"
generated: true
---

# TickRate

```rust
use astra_engine::prelude::*;
```

How many ticks a simulation runs per second.

## Constants

### MAX_HZ

```rust
const MAX_HZ: u32 = 1_000;
```

The highest supported rate. Above it, the length of a tick would lose precision.

### DEFAULT

```rust
const DEFAULT: Self = _;
```

20 ticks per second.

## Functions

### new

```rust
const fn new(hz: u32) -> Option<Self>
```

A rate in ticks per second, or `None` outside `1..=`[`MAX_HZ`](tickrate.md#max_hz).

**Parameters**

- `hz`: `u32`

**Returns** `Option<Self>`

### hz

```rust
const fn hz(self) -> u32
```

Ticks per second.

**Returns** `u32`

### period

```rust
const fn period(self) -> Duration
```

The length of one tick, rounded down to a nanosecond.

**Returns** `Duration`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Display`, `Eq`, `Hash`, `PartialEq`
