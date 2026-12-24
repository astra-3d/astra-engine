---
title: "LandFile"
description: "Shows land from a folder."
kind: "component"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/part.rs"
generated: true
---

# LandFile

```rust
use ae_gem_terrain::LandFile;
```

Shows land from a folder. A world has one land, so only the first of several counts. It lies
where its files say, and not where the entity is.

## Fields

### file

`String`

Its file `land.index`, by its path in the project.

### material

`String`

The file of its material, or nothing for plain colours.

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Eq`, `PartialEq`
