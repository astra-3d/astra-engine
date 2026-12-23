---
title: "Handle"
description: "A slot and its generation."
kind: "struct"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/lib.rs"
generated: true
---

# Handle

```rust
use ae_gem_vfx::Handle;
```

A slot and its generation. Old handles cannot stop a replacement.

## Functions

### slot

```rust
fn slot(self) -> u32
```

An index in the region's pool.

**Returns** `u32`

### serial

```rust
fn serial(self) -> u64
```

Identifies the occupant of this slot.

**Returns** `u64`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
