---
title: "Crowd"
description: "Runs something of a gem for many objects at the same time, as Script::crowd_update does for scripts."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/crowd.rs"
generated: true
---

# Crowd

```rust
use astra_engine::script::Crowd;
```

Runs something of a gem for many objects at the same time, as [`Script::crowd_update`](script.md#crowd_update) does
for scripts. Keep it in a `Local`, so that its memory is used again.

Take from each object what has to change, [`add`](crowd.md#add) it, and [`run`](crowd.md#run).

## Functions

### add

```rust
fn add(&mut self, entity: Entity, sector: Sector, transform: Transform, what: T)
```

Adds an object with something that was taken out of the world.

**Parameters**

- `entity`: `Entity`
- `sector`: [`Sector`](../ae-world/sector.md)
- `transform`: [`Transform`](../ae-world/transform.md)
- `what`: `T`

### run

```rust
fn run(
    &mut self,
    world: &mut World,
    name: &str,
    run: impl Fn(&mut T, &mut One<'_>) + Sync,
    back: impl FnMut(&mut World, Entity, T),
)
```

Runs all that were added, and gives each back with `back`. After that comes what they
have changed about themselves, and then what they wanted to do
[later](one.md#later). The result does not depend on how many cores there are, but on the
order in which they were added. `name` is said if one of them fails.

**Parameters**

- `world`: `&mut World`
- `name`: `&str`
- `run`: [`impl Fn(&mut T, &mut One<'_>) + Sync`](one.md)
- `back`: `impl FnMut(&mut World, Entity, T)`

## Traits

`Debug`, `Default`
