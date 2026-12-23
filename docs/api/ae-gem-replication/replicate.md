---
title: "Replicate"
description: "Names what travels between a server and its clients."
kind: "trait"
package: "ae-gem-replication"
source: "gems/replication/shared/src/registry.rs"
generated: true
---

# Replicate

```rust
use ae_gem_replication::Replicate;
```

Names what travels between a server and its clients.

## What it needs

| Name | What it does |
|---|---|
| [`replicate_with`](#replicate_with) | Like [`replicate`](replicate.md#replicate), with rules about who gets the component and how often. |
| [`command`](#command) | Lets players send a command with [`ToServer`](toserver.md). |
| [`event`](#event) | Lets the server tell players something with [`ToPlayers`](toplayers.md). |
| [`drive`](#drive) | Lets players move entities with this component directly, without waiting for the server. |
| [`travels`](#travels) | Lets a component of a [`Player`](player.md) go with them to another world of [`Worlds`](../ae-gem-net/worlds.md), and wait for them when their connection is lost. |
| [`crosses`](#crosses) | Lets a component of any entity go along when the entity goes over a border between two regions. |
| [`protocol`](#protocol) | What both sides have to agree on. |

### replicate_with

```rust
fn replicate_with<C>(
    &mut self,
    name: &'static str,
    version: u32,
    rules: Rules,
) -> &mut Self
where
    C: Component + Serialize + DeserializeOwned
```

Like [`replicate`](replicate.md#replicate), with rules about who gets the component and how
often. Only the rules of the server count.

**Parameters**

- `name`: `&'static str`
- `version`: `u32`
- `rules`: [`Rules`](rules.md)

**Returns** `&mut Self`

### command

```rust
fn command<T>(&mut self, name: &'static str, version: u32, per_second: u32) -> &mut Self
where
    T: Serialize + DeserializeOwned + Send + Sync + 'static
```

Lets players send a command with [`ToServer`](toserver.md). The server reads it as [`FromPlayer`](fromplayer.md).
Of those above `per_second` from one player, on average over a second, the rest is
ignored.

#### Panics

If the name is taken or the type has one already.

**Parameters**

- `name`: `&'static str`
- `version`: `u32`
- `per_second`: `u32`

**Returns** `&mut Self`

### event

```rust
fn event<T>(&mut self, name: &'static str, version: u32) -> &mut Self
where
    T: Serialize + DeserializeOwned + Send + Sync + 'static
```

Lets the server tell players something with [`ToPlayers`](toplayers.md). A client reads it as
[`FromServer`](fromserver.md). What stays true for a while belongs into a component.

#### Panics

If the name is taken or the type has one already.

**Parameters**

- `name`: `&'static str`
- `version`: `u32`

**Returns** `&mut Self`

### drive

```rust
fn drive<D: Drive>(&mut self, name: &'static str, version: u32) -> &mut Self
```

Lets players move entities with this component directly, without waiting for the
server. See [`Drive`](drive.md), [`DrivenBy`](drivenby.md) and [`Pilot`](pilot.md).

Only the player who moves it gets the component. Name it with
[`replicate`](replicate.md#replicate) as well if others need it, for example to show a jump.

#### Panics

If the name is taken.

**Parameters**

- `name`: `&'static str`
- `version`: `u32`

**Returns** `&mut Self`

### travels

```rust
fn travels<C>(&mut self, name: &'static str, version: u32) -> &mut Self
where
    C: Component + Serialize + DeserializeOwned
```

Lets a component of a [`Player`](player.md) go with them to another world of
[`Worlds`](../ae-gem-net/worlds.md), and wait for them when their connection is lost. Other
components and other entities stay behind. Raise `version` when its fields change.

What must never exist twice belongs in such a component, for example what the player
carries. Do not also keep it elsewhere in the world.

#### Panics

If the name is taken.

**Parameters**

- `name`: `&'static str`
- `version`: `u32`

**Returns** `&mut Self`

### crosses

```rust
fn crosses<C>(&mut self, name: &'static str, version: u32) -> &mut Self
where
    C: Component + Serialize + DeserializeOwned
```

Lets a component of any entity go along when the entity goes over a border between two
regions. What is replicated and what [`drive`](replicate.md#drive) names goes along anyway, so
this is for what only the server knows. Everything else is lost at the border.

It must not name an `Entity` or a tick: both mean something else on the other side.

#### Panics

If the name is taken.

**Parameters**

- `name`: `&'static str`
- `version`: `u32`

**Returns** `&mut Self`

### protocol

```rust
fn protocol(&self, version: u32) -> Protocol
```

What both sides have to agree on. Call it when the gems are built and everything that
travels has its name. `version` is that of the game.

**Parameters**

- `version`: `u32`

**Returns** [`Protocol`](../ae-gem-net/protocol.md)

## What it has

### replicate

```rust
fn replicate<C>(&mut self, name: &'static str, version: u32) -> &mut Self
where
    C: Component + Serialize + DeserializeOwned
```

Shows a component to clients. `name` is what both sides know it by, like
`"game/health"`. Raise `version` when its fields change, so that clients with the old
ones are refused.

#### Panics

If the name is taken, or 64 components are replicated already.

**Parameters**

- `name`: `&'static str`
- `version`: `u32`

**Returns** `&mut Self`
