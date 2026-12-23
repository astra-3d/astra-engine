---
title: "Playback"
description: "The game can play one primary effect and many independent effects."
kind: "resource"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/lib.rs"
generated: true
---

# Playback

```rust
use ae_gem_vfx::Playback;
```

The game can play one primary effect and many independent effects.

## Functions

| Name | What it does |
|---|---|
| [`configure`](#configure) | Change a live effect without restarting its clock. |
| [`controls`](#controls) | Read a live handle's controls. |
| [`primary`](#primary) | The handle used by play. |
| [`play`](#play) | Replace the primary request. |
| [`stop`](#stop) | Stop the primary request. |
| [`current`](#current) | Current primary request and its serial. |
| [`spawn`](#spawn) | Start another effect. |
| [`cancel`](#cancel) | Stop this effect if the handle is still current. |
| [`server_sample`](#server_sample) | The server tick and random seed for a replicated start. |
| [`has_attachments`](#has_attachments) | Whether any emitter needs a parent pose. |
| [`is_empty`](#is_empty) | Whether the region has no requests, including future ones. |
| [`requests`](#requests) | All current requests. |

### configure

```rust
fn configure(&mut self, handle: Handle, settings: Controls) -> bool
```

Change a live effect without restarting its clock. A target may be at
most 4096 metres from the original start. Stale handles have no effect.
Replicated starts keep the original parameters and fixed origin.

**Parameters**

- `handle`: [`Handle`](handle.md)
- `settings`: [`Controls`](controls.md)

**Returns** `bool`

### controls

```rust
fn controls(&self, handle: Handle) -> Option<Controls>
```

Read a live handle's controls.

**Parameters**

- `handle`: [`Handle`](handle.md)

**Returns** [`Option<Controls>`](controls.md)

### primary

```rust
fn primary(&self) -> Option<Handle>
```

The handle used by play.

**Returns** [`Option<Handle>`](handle.md)

### play

```rust
fn play(&mut self, start: Start) -> bool
```

Replace the primary request. Invalid coordinates leave it alone.

**Parameters**

- `start`: [`Start`](start.md)

**Returns** `bool`

### stop

```rust
fn stop(&mut self)
```

Stop the primary request.

### current

```rust
fn current(&self) -> Option<(u64, Start)>
```

Current primary request and its serial.

**Returns** [`Option<(u64, Start)>`](start.md)

### spawn

```rust
fn spawn(&mut self, start: Start, priority: u8) -> Option<Handle>
```

Start another effect. Only a higher priority can displace an existing one.

**Parameters**

- `start`: [`Start`](start.md)
- `priority`: `u8`

**Returns** [`Option<Handle>`](handle.md)

### cancel

```rust
fn cancel(&mut self, handle: Handle) -> bool
```

Stop this effect if the handle is still current.

**Parameters**

- `handle`: [`Handle`](handle.md)

**Returns** `bool`

### server_sample

```rust
fn server_sample(&self, handle: Handle) -> Option<(u64, u32)>
```

The server tick and random seed for a replicated start. Local effects
follow the game clock and use their document seed.

**Parameters**

- `handle`: [`Handle`](handle.md)

**Returns** `Option<(u64, u32)>`

### has_attachments

```rust
fn has_attachments(&self) -> bool
```

Whether any emitter needs a parent pose.

**Returns** `bool`

### is_empty

```rust
fn is_empty(&self) -> bool
```

Whether the region has no requests, including future ones.

**Returns** `bool`

### requests

```rust
fn requests(&self) -> impl Iterator<Item = (Handle, Start, u8)> + '_
```

All current requests. A cancellation may change their order.

**Returns** [`impl Iterator<Item = (Handle, Start, u8)> + '_`](handle.md)

## Traits

`Component`, `Debug`, `Default`, `Resource`
