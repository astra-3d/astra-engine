---
title: "Filled"
description: "A scene in which every link to a pattern has become the objects of that pattern."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/pattern.rs"
generated: true
---

# Filled

```rust
use astra_engine_client::scene::Filled;
```

A scene in which every link to a pattern has become the objects of that pattern.

## Fields

### file

[`SceneFile`](scenefile.md)

The objects. Those that were in the scene before have kept their numbers.

### origins

[`HashMap<ObjectId, ObjectId>`](objectid.md)

For each object out of a pattern, the object of the scene that it belongs to.

## Traits

`Clone`, `Debug`, `Default`
