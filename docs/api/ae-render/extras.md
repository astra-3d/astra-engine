---
title: "Extras"
description: "What a surface can have besides colour, roughness and metal."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/kinds.rs"
generated: true
---

# Extras

```rust
use astra_engine_client::render::Extras;
```

What a surface can have besides colour, roughness and metal. The fields of `Surface` that belong
to something only count if it is here, and what is not here costs nothing.

## Fields

### coat

`bool`

A layer of varnish over the rest, as on cars: `coat`, `coat_roughness` and `coat_normal`.

### fuzz

`bool`

Fibres that stand up, as of velvet: `fuzz` and `fuzz_roughness`.

### stretch

`bool`

Scratches in one direction, as of brushed metal: `stretch` and `scratches`.

### inside

`bool`

Light that goes in and comes out elsewhere, as with skin and leaves: `inside` and `thin`.

### mirrors

`bool`

It mirrors what else is in the picture, and not only the sky. Then it is drawn twice, and
each of its pixels follows a way through the picture.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
