---
title: "Graph"
description: "What a material is made of: nodes, and links between them."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/graph.rs"
generated: true
---

# Graph

```rust
use ae_gem_material_client::Graph;
```

What a material is made of: nodes, and links between them. A file that ends in `.amaterial`
has one as JSON.

## Fields

### nodes

[`Vec<Node>`](node.md)

Every node, those behind first.

### links

[`Vec<Link>`](link.md)

What goes where.

### groups

[`Vec<Group>`](group.md)

Frames around nodes that belong together. They change nothing in the picture.

### notes

[`Vec<Note>`](note.md)

Texts for people.

## Functions

| Name | What it does |
|---|---|
| [`from_json`](#from_json) | Reads the text of a file. |
| [`to_json`](#to_json) | The text for a file. |
| [`node`](#node) | The node with this number. |
| [`free`](#free) | A number that is still free. |
| [`add`](#add) | Adds a node and returns its number. |
| [`set`](#set) | Sets a value of a node. |
| [`link`](#link) | Links an output to an input, in place of what was there. |

### from_json

```rust
fn from_json(text: &str) -> Result<Self, Mistake>
```

Reads the text of a file.

#### Errors

Fails if it is not a graph. Whether it can be drawn is found out by
[`compile`](index.md#compile).

**Parameters**

- `text`: `&str`

**Returns** [`Result<Self, Mistake>`](mistake.md)

### to_json

```rust
fn to_json(&self) -> String
```

The text for a file.

**Returns** `String`

### node

```rust
fn node(&self, id: u64) -> Option<&Node>
```

The node with this number.

**Parameters**

- `id`: `u64`

**Returns** [`Option<&Node>`](node.md)

### free

```rust
fn free(&self) -> u64
```

A number that is still free.

**Returns** `u64`

### add

```rust
fn add(&mut self, kind: &str) -> u64
```

Adds a node and returns its number.

**Parameters**

- `kind`: `&str`

**Returns** `u64`

### set

```rust
fn set(&mut self, node: u64, key: &str, value: Value)
```

Sets a value of a node. Nothing happens without the node.

**Parameters**

- `node`: `u64`
- `key`: `&str`
- `value`: [`Value`](value.md)

### link

```rust
fn link(&mut self, from: (u64, &str), to: (u64, &str))
```

Links an output to an input, in place of what was there.

**Parameters**

- `from`: `(u64, &str)`
- `to`: `(u64, &str)`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
