---
title: "Grower"
description: "Says which plants stand where."
kind: "struct"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/grow.rs"
generated: true
---

# Grower

```rust
use ae_gem_vegetation::Grower;
```

Says which plants stand where. It reads the disk, so it belongs into a thread.

## Functions

### new

```rust
fn new(garden: Garden, land: Option<Land>) -> Self
```

For a garden, and the land that it is on if there is one.

**Parameters**

- `garden`: [`Garden`](garden.md)
- `land`: [`Option<Land>`](../ae-gem-terrain/land.md)

**Returns** `Self`

### cell

```rust
fn cell(&mut self, kind: &PlantKind, cell: CellId) -> Result<Vec<Placed>>
```

All plants of a kind in a cell: those that were painted, and those that grow there.

#### Errors

If a file cannot be read.

**Parameters**

- `kind`: [`&PlantKind`](plantkind.md)
- `cell`: [`CellId`](cellid.md)

**Returns** [`Result<Vec<Placed>>`](placed.md)

## Traits

`Debug`
