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

### paint

`Option<u32>`

The word that says where the paint of a thing is, if the graph looks at paint.

### paint_layers

[`Vec<Layer>`](layer.md)

The four kinds of paint as the graph calls them, or nothing if it does not look at paint.

### land_layers

[`Vec<Layer>`](layer.md)

The eight layers of land as the graph calls them, or nothing if it does not look at land.

### words

`u32`

How many words of 32 bits a material takes, for its parameters and what is
[`fixed`](compiled.md#fixed).

### fixed

`Vec<(u32, f32)>`

Words that are the same in every material. There are none after [`compile`](index.md#compile), which puts
numbers of the graph into the shader.

### holes

`bool`

There are holes where the opacity is below 0.5.

### both_sides

`bool`

It is seen from behind as well.

### see_through

`bool`

Things behind it are seen.

### reach

`f32`

How many metres it moves corners at most.

### decal

`bool`

It lies on other things.

### extras

[`Extras`](../ae-render/extras.md)

What its surface has besides the usual.

## Traits

`Clone`, `Debug`, `PartialEq`
