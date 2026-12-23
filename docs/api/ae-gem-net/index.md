---
title: "ae-gem-net"
description: "A gem with connections between clients and a server over QUIC."
source: "gems/net/shared"
generated: true
---

# ae-gem-net

Connections between clients and a server over QUIC.

A [`Host`](host.md) accepts clients and runs on threads of its own. The world of a server has a
[`ServerLink`](serverlink.md) to it, and the world of a client has a [`ClientLink`](clientlink.md). Both are queues:
nothing in a tick waits for the network.

There are two ways to send:

- **Messages** arrive once and in order. Use them for commands and events.
- **Datagrams** can get lost or overtake each other, but never wait for others. Use them
  for state that the next one replaces.

```rust
use ae_gem_net::{Certificate, ClientConfig, ClientLink, Host, HostConfig, PlayerId, Protocol};

let protocol = Protocol { version: 1, types: 0 };
let certificate = Certificate::self_signed("localhost")?;
let mut config = HostConfig::new("0.0.0.0:7777".parse()?, certificate.clone(), protocol);
config.check = Box::new(|token| match token {
    b"secret" => Ok(PlayerId(1)),
    _ => Err("unknown token".into()),
});
let (host, server_link) = Host::start(config)?;

let client_link = ClientLink::connect(ClientConfig {
    address: "127.0.0.1:7777".parse()?,
    name: "localhost".into(),
    certificate: certificate.der().to_vec(),
    protocol,
    token: b"secret".to_vec(),
    congestion: Default::default(),
})?;
```

[`Worlds`](worlds.md) runs several worlds behind one [`Host`](host.md): channels of a town, rooms, dungeons.

A [`Rehearsal`](rehearsal.md) connects the same links without a network, for tests.

## Network

This is the network. It replicates nothing by itself and persists nothing.

## Structs

| Name | What it is |
|---|---|
| [`Certificate`](certificate.md) | What a client recognises a server by. |
| [`ClientConfig`](clientconfig.md) | How a [`ClientLink`](clientlink.md) finds its server. |
| [`ClientId`](clientid.md) | One connection. |
| [`ClientLink`](clientlink.md) | The connection to a server, as the world of a client sees it. |
| [`Conditions`](conditions.md) | How bad a [`Rehearsal`](rehearsal.md) is. |
| [`Host`](host.md) | Accepts clients, on threads of its own. |
| [`HostConfig`](hostconfig.md) | How a [`Host`](host.md) is set up. |
| [`Limits`](limits.md) | What a client may do before it is disconnected. |
| [`PlayerId`](playerid.md) | A player, as the game knows them. |
| [`Protocol`](protocol.md) | What both sides have to agree on. |
| [`Rehearsal`](rehearsal.md) | Connects worlds without a network, for tests. |
| [`ServerLink`](serverlink.md) | The clients of a server, as its world sees them. |
| [`StopGem`](stopgem.md) | Ends an application after the current tick when the process is asked to stop. |
| [`StopSignal`](stopsignal.md) | Notices when the process is asked to stop: by Ctrl+C, and on Unix also by `SIGTERM`, which is what `kill`, systemd and containers send. |
| [`Traffic`](traffic.md) | How much has been sent or has arrived. |
| [`WorldId`](worldid.md) | The name of a world, which is also a resource in it. |
| [`Worlds`](worlds.md) | Runs many worlds with the clients of one [`Host`](host.md). |
| [`WorldStatus`](worldstatus.md) | A world, as one sees it from outside. |

## Enums

| Name | What it is |
|---|---|
| [`ClientEvent`](clientevent.md) | What happens to a connection. |
| [`Congestion`](congestion.md) | How fast a connection sends when packets get lost. |
| [`OpenError`](openerror.md) | Why a world was not opened. |
| [`SendError`](senderror.md) | Why something was not sent. |
| [`ServerEvent`](serverevent.md) | What happens to the clients of a server. |
