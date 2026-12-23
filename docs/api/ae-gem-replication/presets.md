---
title: "Presets"
description: "Adds preset to an application."
kind: "trait"
package: "ae-gem-replication"
source: "gems/replication/shared/src/preset.rs"
generated: true
---

# Presets

```rust
use ae_gem_replication::Presets;
```

Adds [`preset`](presets.md#preset) to an application.

## What it needs

### preset

```rust
fn preset(&mut self, preset: Preset) -> &mut Self
```

Takes over the values of a preset. Call it on the server and on clients, before
[`protocol`](replicate.md#protocol).

**Parameters**

- `preset`: [`Preset`](preset.md)

**Returns** `&mut Self`
