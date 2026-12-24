---
title: "Terrain"
description: "The state of the land around the camera."
kind: "resource"
package: "ae-gem-terrain-client"
source: "gems/terrain/client/src/stream.rs"
generated: true
---

# Terrain

```rust
use ae_gem_terrain_client::Terrain;
```

The state of the land around the camera.

## Functions

### is_settled

```rust
fn is_settled(&self) -> bool
```

Whether everything that the camera needs is loaded. A game can wait for this behind a
loading screen, after a jump to another place.

**Returns** `bool`

### loaded_pages

```rust
fn loaded_pages(&self) -> usize
```

How many pages are loaded now.

**Returns** `usize`

### received_pages

```rust
fn received_pages(&self) -> u64
```

How many pages have been loaded since the land was opened.

**Returns** `u64`

## Traits

`Component`, `Default`, `Resource`
