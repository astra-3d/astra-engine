---
title: "Offer"
description: "Something that the editor offers to add, ready to use: an object with some parts."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# Offer

```rust
use astra_engine_client::scene::Offer;
```

Something that the editor offers to add, ready to use: an object with some parts.

## Fields

### menu

`&'static str`

The menu in which it is.

### name

`&'static str`

What the object is called.

### parts

[`Vec<Part>`](part.md)

What it is made of.

## Traits

`Clone`, `Debug`, `PartialEq`
