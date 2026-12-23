---
title: "Gem"
description: "A package that adds a feature to a project."
kind: "trait"
package: "ae-app"
source: "crates/ae-app/src/gem.rs"
generated: true
---

# Gem

```rust
use astra_engine::prelude::*;
```

A package that adds a feature to a project.

A gem describes what it needs and what it adds. The application sorts gems by their
requirements, so the order in which a project lists them does not matter.

## What it needs

### info

```rust
fn info(&self) -> GemInfo
```

The gem's name and version, usually [`gem_info!()`](index.md#gem_info).

**Returns** [`GemInfo`](geminfo.md)

### build

```rust
fn build(&self, app: &mut App)
```

Adds systems, resources and entities to the application.

Keep state in the application's world and never in a `static` or in the gem: later
milestones run several worlds in one process and build each from the same gems.

**Parameters**

- `app`: [`&mut App`](app.md)

## What it has

### requires

```rust
fn requires(&self, needs: &mut Requirements)
```

Names the gems that have to be present. They are built first.

**Parameters**

- `needs`: [`&mut Requirements`](requirements.md)
