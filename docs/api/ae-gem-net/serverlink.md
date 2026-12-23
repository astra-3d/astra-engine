---
title: "ServerLink"
description: "The clients of a server, as its world sees them."
kind: "resource"
package: "ae-gem-net"
source: "gems/net/shared/src/host.rs"
generated: true
---

# ServerLink

```rust
use ae_gem_net::ServerLink;
```

The clients of a server, as its world sees them.

## Functions

| Name | What it does |
|---|---|
| [`receive`](#receive) | The next thing that happened, or none until the next tick. |
| [`time`](#time) | The time until which this world goes on now. |
| [`travel`](#travel) | Sends a client to another world of the same [`Worlds`](worlds.md). |
| [`cross`](#cross) | Like [`travel`](serverlink.md#travel), over a border between two regions of one map. |
| [`open`](#open) | Opens another world of this kind. |
| [`worlds`](#worlds) | The worlds that are open, for example to choose a channel. |
| [`hand_over`](#hand_over) | Lets a client go that is leaving or has left, with everything that the player has. |
| [`send`](#send) | Sends a message. |
| [`send_datagram`](#send_datagram) | Sends a datagram. |
| [`max_datagram`](#max_datagram) | The largest datagram that a client can get now. |
| [`round_trip`](#round_trip) | The time for a packet to go to a client and back. |
| [`disconnect`](#disconnect) | Disconnects a client at once and tells it why. |
| [`clients`](#clients) | Everyone who is connected. |

### receive

```rust
fn receive(&mut self) -> Option<ServerEvent>
```

The next thing that happened, or none until the next tick.

A player has one connection at a time. A second one ends the first, and
[`ServerEvent::Left`](serverevent.md#left) for that comes before [`ServerEvent::Joined`](serverevent.md#joined) for the new one.

**Returns** [`Option<ServerEvent>`](serverevent.md)

### time

```rust
fn time(&self) -> Duration
```

The time until which this world goes on now. All worlds of the same
[`Worlds`](worlds.md) have the same time, while each has ticks of its own.

**Returns** `Duration`

### travel

```rust
fn travel(&self, client: ClientId, to: WorldId)
```

Sends a client to another world of the same [`Worlds`](worlds.md). In a later
tick, [`ServerEvent::Leaving`](serverevent.md#leaving) or [`ServerEvent::Refused`](serverevent.md#refused) says what becomes of it.

**Parameters**

- `client`: [`ClientId`](clientid.md)
- `to`: [`WorldId`](worldid.md)

### cross

```rust
fn cross(&self, client: ClientId, to: WorldId)
```

Like [`travel`](serverlink.md#travel), over a border between two regions of one map. The
client is not told: what is said to it goes on without a mark, and nothing that it
says is ignored. So the other world has to go on where this one stops, which the
replication gem does. A region is never full.

**Parameters**

- `client`: [`ClientId`](clientid.md)
- `to`: [`WorldId`](worldid.md)

### open

```rust
fn open(&self, kind: &'static str) -> Option<WorldId>
```

Opens another world of this kind. Clients can be sent there at once. If it cannot be
opened, they are refused. None if this world is not part of [`Worlds`](worlds.md).

**Parameters**

- `kind`: `&'static str`

**Returns** [`Option<WorldId>`](worldid.md)

### worlds

```rust
fn worlds(&self) -> Arc<[WorldStatus]>
```

The worlds that are open, for example to choose a channel. Players can come and go
before anyone gets there.

**Returns** [`Arc<[WorldStatus]>`](worldstatus.md)

### hand_over

```rust
fn hand_over(&mut self, client: ClientId, luggage: Bytes)
```

Lets a client go that is leaving or has left, with everything that the player has.
From now on that does not belong to this world: forget it in the same moment, or it
exists twice. The next world gets it with [`ServerEvent::Joined`](serverevent.md#joined).

**Parameters**

- `client`: [`ClientId`](clientid.md)
- `luggage`: `Bytes`

### send

```rust
fn send(&self, client: ClientId, message: Bytes) -> Result<(), SendError>
```

Sends a message.

#### Errors

If it is empty or larger than a megabyte, or the client is gone or does not keep up.

**Parameters**

- `client`: [`ClientId`](clientid.md)
- `message`: `Bytes`

**Returns** [`Result<(), SendError>`](senderror.md)

### send_datagram

```rust
fn send_datagram(&self, client: ClientId, datagram: &[u8]) -> Result<(), SendError>
```

Sends a datagram.

#### Errors

If it is larger than [`max_datagram`](serverlink.md#max_datagram), or the client is gone or
does not keep up. It can get lost without an error.

**Parameters**

- `client`: [`ClientId`](clientid.md)
- `datagram`: `&[u8]`

**Returns** [`Result<(), SendError>`](senderror.md)

### max_datagram

```rust
fn max_datagram(&self, client: ClientId) -> Option<usize>
```

The largest datagram that a client can get now. It can change while connected.

**Parameters**

- `client`: [`ClientId`](clientid.md)

**Returns** `Option<usize>`

### round_trip

```rust
fn round_trip(&self, client: ClientId) -> Option<Duration>
```

The time for a packet to go to a client and back.

**Parameters**

- `client`: [`ClientId`](clientid.md)

**Returns** `Option<Duration>`

### disconnect

```rust
fn disconnect(&self, client: ClientId, reason: &str)
```

Disconnects a client at once and tells it why. Messages that are still under way may
not arrive. [`ServerEvent::Left`](serverevent.md#left) follows.

**Parameters**

- `client`: [`ClientId`](clientid.md)
- `reason`: `&str`

### clients

```rust
fn clients(&self) -> impl Iterator<Item = ClientId>
```

Everyone who is connected.

**Returns** [`impl Iterator<Item = ClientId>`](clientid.md)

## Traits

`Component`, `Resource`
