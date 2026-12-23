---
title: "Worlds"
description: "Runs many worlds with the clients of one Host."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/worlds.rs"
generated: true
---

# Worlds

```rust
use ae_gem_net::Worlds;
```

Runs many worlds with the clients of one [`Host`](host.md).

Each kind of world is an [`App`](../ae-app/app.md) of its own. All of them have to be built from the same
types and at the same tick rate, because one client plays in all of them.

- **Channels** are several worlds of one kind. The entry chooses, for example the one
  with the fewest players.
- **Rooms** are opened when they are needed. One closes when a system in it raises an
  [`ExitRequest`](../ae-app/exitrequest.md), or with [`close`](worlds.md#close).
- **A panic** ends only the world in which it happened. Nothing in it is used again,
  because it can be half changed. Its players are disconnected and can come back, to
  another world. This needs `panic = "unwind"`, which is the default of Cargo.
- **A lost connection** keeps its place for a while, and the player comes back to the
  same world.
- **Moving**: a rule sends a player to another world with [`ServerLink::travel`](serverlink.md#travel), over the
  same connection. What the player has is always in one place only. If something fails on
  the way, it can be lost with the world that has it, and never exists twice.

```rust
use ae_gem_net::{ServerLink, Worlds};
use astra_engine::prelude::*;

let mut worlds = Worlds::new(link);
worlds.kind("town", 200, town);
worlds.open("town")?;
worlds.open("town")?;
// The emptiest.
worlds.entry(|_player, worlds| {
    let open = worlds.iter().filter(|world| !world.is_full());
    open.min_by_key(|world| world.players).map(|world| world.id)
});
worlds.run(|_worlds| {});
```

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | No worlds yet. |
| [`kind`](#kind) | Says how a kind of world is built, and how many players it takes. |
| [`entry`](#entry) | Decides where a player enters. |
| [`keep_places`](#keep_places) | How long the place of a player is kept whose connection has ended. |
| [`threads`](#threads) | On how many threads [`run`](worlds.md#run) runs the worlds. |
| [`most`](#most) | How many worlds can be open at once, so that a mistake in a rule cannot fill the memory. |
| [`open`](#open) | Opens a world of this kind, and runs its [`Startup`](../ae-app/startup.md). |
| [`close`](#close) | Closes a world, at the end of its tick if it is in one. |
| [`close_all`](#close_all) | Closes all worlds, for example when a [`StopSignal`](stopsignal.md) says so. |
| [`list`](#list) | The worlds that are open, the oldest first. |
| [`app`](#app) | What is in a world, for tests and tools. |
| [`run`](#run) | Runs in real time until no world is open, on several [`threads`](worlds.md#threads). |
| [`step`](#step) | Hands out what has arrived and runs the ticks that are due after `elapsed` real time, one world after the other. |

### new

```rust
fn new(link: ServerLink) -> Self
```

No worlds yet. Players enter the first that has a place, unless [`entry`](worlds.md#entry)
says something else.

**Parameters**

- `link`: [`ServerLink`](serverlink.md)

**Returns** `Self`

### kind

```rust
fn kind(
    &mut self,
    name: &'static str,
    places: usize,
    build: impl Fn() -> App + Send + Sync + 'static,
) -> &mut Self
```

Says how a kind of world is built, and how many players it takes.

**Parameters**

- `name`: `&'static str`
- `places`: `usize`
- `build`: [`impl Fn() -> App + Send + Sync + 'static`](../ae-app/app.md)

**Returns** `&mut Self`

### entry

```rust
fn entry(
    &mut self,
    choose: impl FnMut(PlayerId, &[WorldStatus]) -> Option<WorldId> + 'static,
) -> &mut Self
```

Decides where a player enters. Without a world, or with one that is full, the player
is sent away. It is not asked about those whose place was kept.

**Parameters**

- `choose`: [`impl FnMut(PlayerId, &[WorldStatus]) -> Option<WorldId> + 'static`](playerid.md)

**Returns** `&mut Self`

### keep_places

```rust
fn keep_places(&mut self, time: Duration) -> &mut Self
```

How long the place of a player is kept whose connection has ended. Usually a minute.

**Parameters**

- `time`: `Duration`

**Returns** `&mut Self`

### threads

```rust
fn threads(&mut self, threads: usize) -> &mut Self
```

On how many threads [`run`](worlds.md#run) runs the worlds. Usually as many as there are
cores. A world that is slow only holds up its own thread.

**Parameters**

- `threads`: `usize`

**Returns** `&mut Self`

### most

```rust
fn most(&mut self, worlds: usize) -> &mut Self
```

How many worlds can be open at once, so that a mistake in a rule cannot fill the
memory. Usually 1,000.

**Parameters**

- `worlds`: `usize`

**Returns** `&mut Self`

### open

```rust
fn open(&mut self, kind: &'static str) -> Result<WorldId, OpenError>
```

Opens a world of this kind, and runs its [`Startup`](../ae-app/startup.md). This waits until it has started;
[`ServerLink::open`](serverlink.md#open) does not.

#### Errors

If it cannot be opened. The others go on.

**Parameters**

- `kind`: `&'static str`

**Returns** [`Result<WorldId, OpenError>`](worldid.md)

### close

```rust
fn close(&mut self, id: WorldId, reason: &str) -> bool
```

Closes a world, at the end of its tick if it is in one. Its players are disconnected
and told why. False if it is not open.

**Parameters**

- `id`: [`WorldId`](worldid.md)
- `reason`: `&str`

**Returns** `bool`

### close_all

```rust
fn close_all(&mut self, reason: &str)
```

Closes all worlds, for example when a [`StopSignal`](stopsignal.md) says so. After
that, [`run`](worlds.md#run) returns.

**Parameters**

- `reason`: `&str`

### list

```rust
fn list(&self) -> Vec<WorldStatus>
```

The worlds that are open, the oldest first.

**Returns** [`Vec<WorldStatus>`](worldstatus.md)

### app

```rust
fn app(&mut self, id: WorldId) -> Option<&mut App>
```

What is in a world, for tests and tools. While [`run`](worlds.md#run) goes on, None if the
world is in a tick.

**Parameters**

- `id`: [`WorldId`](worldid.md)

**Returns** [`Option<&mut App>`](../ae-app/app.md)

### run

```rust
fn run(&mut self, manage: impl FnMut(&mut Self))
```

Runs in real time until no world is open, on several [`threads`](worlds.md#threads). So no
world can have data that must stay on one thread. `manage` is called again and again,
to open and close worlds, and should be quick: everything waits for it.

A world that has panicked is not opened again by itself: if a player can cause it,
they could do so for ever.

#### Panics

If `manage` or the choice of the [`entry`](worlds.md#entry) panics, or the system has no
threads left.

**Parameters**

- `manage`: `impl FnMut(&mut Self)`

### step

```rust
fn step(&mut self, elapsed: Duration)
```

Hands out what has arrived and runs the ticks that are due after `elapsed` real time,
one world after the other. For tests and programs with a loop of their own.

**Parameters**

- `elapsed`: `Duration`
