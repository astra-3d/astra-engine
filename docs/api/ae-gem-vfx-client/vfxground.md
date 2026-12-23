---
title: "VfxGround"
description: "Install before render startup."
kind: "resource"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/ground.rs"
generated: true
---

# VfxGround

```rust
use ae_gem_vfx_client::VfxGround;
```

Install before render startup. The page array is only borrowed at load time.

## Fields

### version

`u64`

Game-defined revision of this exact set of heights.

## Functions

### new

```rust
fn new(first: PageId, scale: Scale, pages: &[&Page], version: u64) -> Option<Self>
```

A square of 1 to 4 level-zero pages per side, ordered by x then z.
The first page supplies the low corner. Adjacent edges must agree.

**Parameters**

- `first`: [`PageId`](../ae-gem-terrain/pageid.md)
- `scale`: [`Scale`](../ae-gem-terrain/scale.md)
- `pages`: [`&[&Page]`](../ae-gem-terrain/page.md)
- `version`: `u64`

**Returns** `Option<Self>`

## Traits

`Component`, `Resource`
