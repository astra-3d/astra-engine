---
title: "ShownLand"
description: "The land that is there now, for whoever draws it or makes it solid."
kind: "resource"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/part.rs"
generated: true
---

# ShownLand

```rust
use ae_gem_terrain::ShownLand;
```

The land that is there now, for whoever draws it or makes it solid. It comes from a gem that
got it when the program began, or from the first [`LandFile`](landfile.md).

## Fields

### land

[`Option<Land>`](land.md)

The land.

### entity

`Option<Entity>`

The entity with the [`LandFile`](landfile.md).

## Functions

### is_other

```rust
fn is_other(&self, before: Option<&Land>) -> bool
```

Whether another land has come, or none is there any more.

**Parameters**

- `before`: [`Option<&Land>`](land.md)

**Returns** `bool`

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
