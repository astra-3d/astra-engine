---
title: "EffectFiles"
description: "The effects of the project, by their paths in it, such as effects/embers.avfx."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/part.rs"
generated: true
---

# EffectFiles

```rust
use ae_gem_vfx_client::EffectFiles;
```

The effects of the project, by their paths in it, such as `effects/embers.avfx`. They are
found once, before the first picture.

## Functions

### get

```rust
fn get(&self, path: &str) -> Option<EffectId>
```

The number of an effect.

**Parameters**

- `path`: `&str`

**Returns** [`Option<EffectId>`](../ae-gem-vfx/effectid.md)

## Traits

`Component`, `Debug`, `Default`, `Resource`
