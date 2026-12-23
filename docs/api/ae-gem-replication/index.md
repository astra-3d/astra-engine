---
title: "ae-gem-replication"
description: "A gem that shows the entities of a server to its clients."
source: "gems/replication/shared"
generated: true
---

# ae-gem-replication

Shows the entities of a server to its clients.

The game names the components that travel, in code that server and client share:

```rust
use ae_gem_replication::{Replicate, Replicated, ReplicationGem};
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Component, Serialize, Deserialize)]
struct Health(u32);

let mut app = App::new();
app.add_gem(ReplicationGem);
app.replicate::<Health>("game/health", 1);
// What server and client have to agree on.
let protocol = app.protocol(1);

// On a server, clients see the entities that have this, if they are near their viewpoint.
app.world_mut().spawn((Replicated, Transform::IDENTITY, Health(100)));
```

A world with a [`ServerLink`](../ae-gem-net/serverlink.md) sends, and one with a
[`ClientLink`](../ae-gem-net/clientlink.md) receives.

Each client is an entity with a [`Player`](player.md) on the server. The game gives it a
[`Viewpoint`](viewpoint.md), and moves that with the camera or the character:

```rust
fn welcome(new: Query<Entity, Added<Player>>, mut commands: Commands) {
    for player in &new {
        commands.entity(player).insert(Viewpoint {
            position: Position::new(Sector::ORIGIN, Vec3::ZERO),
            radius: 500.0,
        });
    }
}
```

[`Audience`](audience.md) hides an entity from players who may not know of it. [`Rules`](rules.md) do the same for
a single component: what a character carries is only for its [`Owner`](owner.md).

Players send commands, and rules on the server decide what becomes of them:

```rust
#[derive(Serialize, Deserialize)]
struct Stop(NetId);

#[derive(Component)]
struct Owner(ae_gem_net::PlayerId);

fn stop(mut orders: MessageReader<FromPlayer<Stop>>, sight: Sight, owners: Query<&Owner>) {
    for order in orders.read() {
        let Some(unit) = sight.entity(order.client, order.command.0) else {
            continue;
        };
        if owners.get(unit).is_ok_and(|owner| owner.0 == order.id) {
            // It is theirs, so it stops.
        }
    }
}

// At most ten per second from each player.
app.command::<Stop>("game/stop", 1, 10);
app.add_systems(FixedUpdate, stop.after(ReplicationSet::Receive));
```

A player moves a character directly with a [`Drive`](drive.md): it reacts at once, and the server
still decides.

With [`Worlds`](../ae-gem-net/worlds.md), a rule sends a player to another world. Components of
the [`Player`](player.md) that were named with [`travels`](replicate.md#travels) go along. In both
worlds the usual rules do the rest: the player is gone from one and new in the other.

```rust
#[derive(Component, Serialize, Deserialize)]
struct Bag(Vec<u32>);

#[derive(Serialize, Deserialize)]
struct EnterDungeon;

fn enter(mut orders: MessageReader<FromPlayer<EnterDungeon>>, link: Res<ServerLink>) {
    for order in orders.read() {
        if let Some(dungeon) = link.open("dungeon") {
            link.travel(order.client, dungeon);
        }
    }
}

/// Only newcomers have none.
fn equip(new: Query<Entity, (Added<Player>, Without<Bag>)>, mut commands: Commands) {
    for player in &new {
        commands.entity(player).insert(Bag(vec![1]));
    }
}

app.travels::<Bag>("game/bag", 1);
```

A [`Preset`](preset.md) sets the tick rate and the budget for a type of game.

## Network

This gem replicates [`Transform`](../ae-world/transform.md) with [`Sector`](../ae-world/sector.md), and what the game names. It persists
nothing.

Entities appear and disappear by message. What changes about them goes by datagram, with
the newest values, until the client says that it has them. So a lost datagram delays
something and never breaks anything, and a value that changes again is not sent twice.

Each client gets a budget of bytes. When there is more to say, what is near and what has
waited long goes first.

## Structs

| Name | What it is |
|---|---|
| [`Allies`](allies.md) | Players with one of these [`Groups`](groups.md) get the components of this entity that are for allies. |
| [`Area`](area.md) | A rectangle of a map, seen from above. |
| [`Audience`](audience.md) | Only players with one of these [`Groups`](groups.md) get to know about this entity. |
| [`Body`](body.md) | Where something is that a player moves. |
| [`ClientSettings`](clientsettings.md) | How a client shows what it gets. |
| [`Crossed`](crossed.md) | This [`Player`](player.md) came over a border, together with the character. |
| [`Driven`](driven.md) | On a client, the entity that it moves. |
| [`DrivenBy`](drivenby.md) | On a server, the client that moves this entity. |
| [`FromPlayer`](fromplayer.md) | What a player wants to do, on the server. |
| [`FromServer`](fromserver.md) | Something that the server tells this client. |
| [`Groups`](groups.md) | The groups that a [`Player`](player.md) belongs to, with one bit for each. |
| [`Importance`](importance.md) | How much more urgent news about this entity are than about others at the same distance. |
| [`Known`](known.md) | The entities of the server that this client knows. |
| [`Leaving`](leaving.md) | A [`Player`](player.md) with this goes to another world at the end of this tick. |
| [`Map`](map.md) | A map whose regions are worlds of the same [`Worlds`](../ae-gem-net/worlds.md). |
| [`NetId`](netid.md) | Names an entity in the same way on the server and on its clients. |
| [`Owner`](owner.md) | To whom an entity belongs. |
| [`Pilot`](pilot.md) | On a client: what the player does, and where that leads. |
| [`Player`](player.md) | A client, as an entity of the server. |
| [`Preset`](preset.md) | Values that fit a type of game. |
| [`Refused`](refused.md) | A player was sent to a world that is full or closed, and stays. |
| [`Region`](region.md) | Makes this world a region of a map. |
| [`Replicated`](replicated.md) | On a server, clients see this entity. |
| [`ReplicationGem`](replicationgem.md) | Shows entities with [`Replicated`](replicated.md) to clients. |
| [`Roams`](roams.md) | An entity with this goes over borders by itself, with what is replicated and what [`crosses`](replicate.md#crosses). |
| [`Rules`](rules.md) | How a component travels. |
| [`ServerSettings`](serversettings.md) | What a server may send. |
| [`Sight`](sight.md) | Finds entities that players name in their commands. |
| [`ToPlayers`](toplayers.md) | Sends events to players, at the end of the tick. |
| [`ToServer`](toserver.md) | Sends commands to the server, at the end of the tick. |
| [`Viewpoint`](viewpoint.md) | From where a [`Player`](player.md) sees the world. |

## Enums

| Name | What it is |
|---|---|
| [`ReplicationSet`](replicationset.md) | The parts of a tick in which this gem works. |
| [`To`](to.md) | Who gets to know a component. |

## Traits

| Name | What it is |
|---|---|
| [`Drive`](drive.md) | How something moves that a player controls. |
| [`Presets`](presets.md) | Adds [`preset`](presets.md#preset) to an application. |
| [`Replicate`](replicate.md) | Names what travels between a server and its clients. |
