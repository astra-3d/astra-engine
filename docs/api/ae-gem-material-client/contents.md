---
title: "Contents"
description: "What a file .amaterial has in it."
kind: "enum"
package: "ae-gem-material-client"
source: "gems/material/client/src/files.rs"
generated: true
---

# Contents

```rust
use ae_gem_material_client::Contents;
```

What a file `.amaterial` has in it.

## Variants

### Graph

Nodes.

- [`Graph`](graph.md)

### Look

Another file with other values.

- [`Look`](look.md)

## Functions

### from_json

```rust
fn from_json(text: &str) -> Result<Self, Mistake>
```

Reads the text of a file.

#### Errors

Fails if it is neither of the two.

**Parameters**

- `text`: `&str`

**Returns** [`Result<Self, Mistake>`](mistake.md)

### to_json

```rust
fn to_json(&self) -> String
```

The text for a file.

**Returns** `String`

## Traits

`Clone`, `Debug`, `PartialEq`
