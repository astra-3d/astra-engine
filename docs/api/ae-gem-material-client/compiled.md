---
title: "Compiled"
description: "What a graph becomes."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/compile.rs"
generated: true
---

# Compiled

```rust
use ae_gem_material_client::Compiled;
```

What a graph becomes.

## Fields

### wgsl

`String`

The function `surface` and what it calls. It is what a
[`Kind`](../ae-render/kind.md) needs.

### parameters

[`Vec<Parameter>`](parameter.md)

What a material can set.

### words

`u32`

How many words of 32 bits a material takes, for its parameters and what is
[`fixed`](compiled.md#fixed).

### fixed

`Vec<(u32, f32)>`

Words that are the same in every material. There are none after [`compile`](index.md#compile), which puts
numbers of the graph into the shader.

## Traits

`Clone`, `Debug`, `PartialEq`
