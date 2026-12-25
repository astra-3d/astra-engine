---
title: "ShownPlants"
description: "The garden that is there now."
kind: "resource"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/part.rs"
generated: true
---

# ShownPlants

```rust
use ae_gem_vegetation::ShownPlants;
```

The garden that is there now. It comes from a gem that got it when the program began, or from
the first [`PlantsFile`](plantsfile.md).

## Fields

### garden

[`Option<Garden>`](garden.md)

The garden.

### entity

`Option<Entity>`

The entity with the [`PlantsFile`](plantsfile.md).

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
