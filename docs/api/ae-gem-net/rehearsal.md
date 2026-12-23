---
title: "Rehearsal"
description: "Connects worlds without a network, for tests."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/rehearsal.rs"
generated: true
---

# Rehearsal

```rust
use ae_gem_net::Rehearsal;
```

Connects worlds without a network, for tests. Time goes on with each
[`step`](rehearsal.md#step), and the same steps always have the same result.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A server without clients. |
| [`connect`](#connect) | Lets a player in. |
| [`set_step`](#set_step) | Sets how long a step is, which is 50 ms otherwise. |
| [`set_conditions`](#set_conditions) | Changes how bad the network is. |
| [`traffic_to_clients`](#traffic_to_clients) | Everything that the server has sent to its clients. |
| [`step`](#step) | Goes on by one step, which is usually one tick. |

### new

```rust
fn new(conditions: Conditions) -> (Self, ServerLink)
```

A server without clients.

**Parameters**

- `conditions`: [`Conditions`](conditions.md)

**Returns** [`(Self, ServerLink)`](serverlink.md)

### connect

```rust
fn connect(&mut self, player: PlayerId) -> ClientLink
```

Lets a player in. Both sides know at once.

**Parameters**

- `player`: [`PlayerId`](playerid.md)

**Returns** [`ClientLink`](clientlink.md)

### set_step

```rust
fn set_step(&mut self, step: Duration)
```

Sets how long a step is, which is 50 ms otherwise. Links tell their round trip with it.

**Parameters**

- `step`: `Duration`

### set_conditions

```rust
fn set_conditions(&mut self, conditions: Conditions)
```

Changes how bad the network is.

**Parameters**

- `conditions`: [`Conditions`](conditions.md)

### traffic_to_clients

```rust
fn traffic_to_clients(&self) -> Traffic
```

Everything that the server has sent to its clients.

**Returns** [`Traffic`](traffic.md)

### step

```rust
fn step(&mut self)
```

Goes on by one step, which is usually one tick.
