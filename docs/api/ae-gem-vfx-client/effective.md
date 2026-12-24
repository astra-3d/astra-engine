---
title: "Effective"
description: "Effects for Me."
kind: "trait"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/part.rs"
generated: true
---

# Effective

```rust
use ae_gem_vfx_client::Effective;
```

Effects for [`Me`](../ae-script/me.md). Paths are those of files in the project. Without the
[gem](vfxviewgem.md), as on a server, nothing of this is seen.

## What it needs

### play_effect

```rust
fn play_effect(&mut self, file: &str) -> bool
```

Shows an effect once at the place of the object, where it stays, also if the object goes:
`me.play_effect("effects/hit.avfx")`. One that never ends by itself needs the part
`Effect`, or it goes on for ever. False if there is no such effect.

**Parameters**

- `file`: `&str`

**Returns** `bool`

### start_effect

```rust
fn start_effect(&mut self)
```

Begins the part `Effect` of the object, or begins it again.

### stop_effect

```rust
fn stop_effect(&mut self)
```

Ends the part `Effect` of the object.
