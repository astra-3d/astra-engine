---
title: "Export"
description: "Land that Astra Terrain exported with its node Export World, set to Godot."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/export.rs"
generated: true
---

# Export

```rust
use ae_gem_terrain::Export;
```

Land that Astra Terrain exported with its node Export World, set to Godot. That setting
has the axes of the engine.

Its tiles do not have to be as large as sectors. The land is read at the places where the
engine needs it.

## Functions

### open

```rust
fn open(manifest: impl AsRef<Path>) -> Result<Self>
```

Reads the manifest, which is the file that ends with `.json`.

#### Errors

If it cannot be read, was made for another engine than Godot, or does not make sense.

**Parameters**

- `manifest`: `impl AsRef<Path>`

**Returns** `Result<Self>`

### area

```rust
fn area(&self, first: Sector) -> Area
```

The sectors it covers, if its north-west corner is that of `first`. Its last sectors
may reach over its edge, where the land goes on at the height of the edge.

**Parameters**

- `first`: [`Sector`](../ae-world/sector.md)

**Returns** [`Area`](area.md)

### scale

```rust
fn scale(&self) -> Scale
```

The finest scale for its heights.

**Returns** [`Scale`](scale.md)

## Traits

`Debug`, `Source`
