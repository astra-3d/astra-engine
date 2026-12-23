---
title: "VfxAssets"
description: "A bounded set of effects loaded before render startup."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/asset.rs"
generated: true
---

# VfxAssets

```rust
use ae_gem_vfx_client::VfxAssets;
```

A bounded set of effects loaded before render startup. Insert this or a single VfxAsset.

## Functions

### add

```rust
fn add(&mut self, asset: VfxAsset) -> Result<()>
```

Register one file. IDs must be unique.

#### Errors

A duplicate or a full asset list leaves the registry unchanged.

**Parameters**

- `asset`: [`VfxAsset`](vfxasset.md)

**Returns** `Result<()>`

## Traits

`Component`, `Default`, `Resource`
