---
title: "ClientLink"
description: "The connection to a server, as the world of a client sees it."
kind: "resource"
package: "ae-gem-net"
source: "gems/net/shared/src/client.rs"
generated: true
---

# ClientLink

```rust
use ae_gem_net::ClientLink;
```

The connection to a server, as the world of a client sees it. Dropping it leaves the
server.

## Functions

| Name | What it does |
|---|---|
| [`connect`](#connect) | Begins to connect. |
| [`receive`](#receive) | The next thing that happened, or none until the next tick. |
| [`send`](#send) | Sends a message. |
| [`send_datagram`](#send_datagram) | Sends a datagram. |
| [`received`](#received) | Everything that has arrived from the server, with what QUIC adds but without the headers of IP and UDP. |
| [`round_trip`](#round_trip) | The time for a packet to go to the server and back. |

### connect

```rust
fn connect(settings: ClientConfig) -> Result<Self>
```

Begins to connect. [`receive`](clientlink.md#receive) says how it goes.

#### Errors

If the certificate or the token cannot be used, or the system has no socket left.

**Parameters**

- `settings`: [`ClientConfig`](clientconfig.md)

**Returns** `Result<Self>`

### receive

```rust
fn receive(&mut self) -> Option<ClientEvent>
```

The next thing that happened, or none until the next tick.

**Returns** [`Option<ClientEvent>`](clientevent.md)

### send

```rust
fn send(&self, message: Bytes) -> Result<(), SendError>
```

Sends a message. Before the server has let the player in, it waits.

#### Errors

If the message is empty, or the connection is closed or does not keep up.

**Parameters**

- `message`: `Bytes`

**Returns** [`Result<(), SendError>`](senderror.md)

### send_datagram

```rust
fn send_datagram(&self, datagram: &[u8]) -> Result<(), SendError>
```

Sends a datagram.

#### Errors

If it is too large, or the connection is not open or does not keep up. It can get lost
without an error.

**Parameters**

- `datagram`: `&[u8]`

**Returns** [`Result<(), SendError>`](senderror.md)

### received

```rust
fn received(&self) -> Option<Traffic>
```

Everything that has arrived from the server, with what QUIC adds but without the
headers of IP and UDP. None before it is connected.

**Returns** [`Option<Traffic>`](traffic.md)

### round_trip

```rust
fn round_trip(&self) -> Option<Duration>
```

The time for a packet to go to the server and back. None before it is connected.

**Returns** `Option<Duration>`

## Traits

`Component`, `Resource`
