---
title: "FilmEnded"
description: "Scripts hear this when a film has come to its end, or was skipped, but not if it was stopped."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/script.rs"
generated: true
---

# FilmEnded

```rust
use ae_gem_film::FilmEnded;
```

Scripts hear this when a film has come to its end, or was [skipped](filmed.md#skip_film), but not
if it was stopped. Everybody does who listens.

## Fields

### film

`Entity`

The object that played it.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
