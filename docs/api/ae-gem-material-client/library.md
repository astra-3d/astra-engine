---
title: "Library"
description: "Files that graphs use: other graphs, and WGSL."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/library.rs"
generated: true
---

# Library

```rust
use ae_gem_material_client::Library;
```

Files that graphs use: other graphs, and WGSL.

A gem that brings nodes along [gives](materials.md#give) them to the one in
[`Materials`](materials.md).

## Fields

### quality

[`Quality`](quality.md)

What the node "By quality" gives.

## Functions

| Name | What it does |
|---|---|
| [`put`](#put) | Puts a file in, by its path in the project. |
| [`clear`](#clear) | Takes the files of the project out. |
| [`names`](#names) | The names of what gems have, and the files that were put in. |
| [`mistake`](#mistake) | What is wrong with a file, if it cannot be used. |
| [`gather`](#gather) | Reads the files that a graph needs, and those that they need, with `read` if they are not known. |
| [`form`](#form) | How a node looks from outside. |
| [`form_of`](#form_of) | The same for a node that has this file. |
| [`compile`](#compile) | [`compile`](index.md#compile) for a graph that uses other files. |

### put

```rust
fn put(&mut self, file: &str, text: &str)
```

Puts a file in, by its path in the project.

**Parameters**

- `file`: `&str`
- `text`: `&str`

### clear

```rust
fn clear(&mut self)
```

Takes the files of the project out. What gems have stays.

### names

```rust
fn names(&self) -> impl Iterator<Item = &str>
```

The names of what gems have, and the files that were put in.

**Returns** `impl Iterator<Item = &str>`

### mistake

```rust
fn mistake(&self, file: &str) -> Option<&Mistake>
```

What is wrong with a file, if it cannot be used.

**Parameters**

- `file`: `&str`

**Returns** [`Option<&Mistake>`](mistake.md)

### gather

```rust
fn gather(
    &mut self,
    graph: &Graph,
    read: impl FnMut(&str) -> Result<String, String>,
) -> BTreeSet<String>
```

Reads the files that a graph needs, and those that they need, with `read` if they are not
known. Returns all of them that are in the project.

**Parameters**

- `graph`: [`&Graph`](graph.md)
- `read`: `impl FnMut(&str) -> Result<String, String>`

**Returns** `BTreeSet<String>`

### form

```rust
fn form(&self, node: &Node) -> Option<Form>
```

How a node looks from outside. None if there is no such kind, or its file cannot be used.

**Parameters**

- `node`: [`&Node`](node.md)

**Returns** [`Option<Form>`](form.md)

### form_of

```rust
fn form_of(&self, file: &str) -> Option<Form>
```

The same for a node that has this file.

**Parameters**

- `file`: `&str`

**Returns** [`Option<Form>`](form.md)

### compile

```rust
fn compile(&self, graph: &Graph) -> Result<Compiled, Mistake>
```

[`compile`](index.md#compile) for a graph that uses other files.

#### Errors

Tells the first mistake that keeps it from being drawn.

**Parameters**

- `graph`: [`&Graph`](graph.md)

**Returns** [`Result<Compiled, Mistake>`](compiled.md)

## Traits

`Clone`, `Debug`, `Default`
