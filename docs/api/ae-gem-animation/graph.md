---
title: "Graph"
description: "A graph as in its file, which is JSON and ends in .agraph."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Graph

```rust
use ae_gem_animation::Graph;
```

A graph as in its file, which is JSON and ends in `.agraph`.

```rust
use ae_gem_animation::Graph;

let graph = Graph::from_text(
    r#"{
        "values": [{ "name": "armed" }],
        "layers": [{
            "states": [
                { "name": "Go", "fits": true, "does": { "line": {
                    "by": "speed",
                    "motions": [[0, "Idle"], [1.4, "Walk"], [5.8, "Jog_Fwd"]]
                } } },
                { "name": "Guard", "does": { "motion": "Sword_Idle" } }
            ],
            "ways": [
                { "from": ["Go"], "to": "Guard", "when": [{ "on": "armed" }] },
                { "from": ["Guard"], "to": "Go", "when": [{ "off": "armed" }] }
            ]
        }]
    }"#,
);
assert!(graph.is_ok());
```

## Fields

### values

[`Vec<GraphValue>`](graphvalue.md)

Numbers that scripts set, and that decide what happens. Those in [`Auto`](auto.md) are there
without being named here.

### layers

[`Vec<Layer>`](layer.md)

The first one moves the whole body. Each one after it goes over those before.

### events

[`Vec<Moment>`](moment.md)

What scripts are told at some place of a movement.

### curves

[`Vec<Course>`](course.md)

Values that movements set while they are seen.

## Functions

| Name | What it does |
|---|---|
| [`plan`](#plan) | Makes the graph ready for a model. |
| [`read`](#read) | Reads a `.agraph` file. |
| [`from_text`](#from_text) | The graph in a text. |
| [`to_text`](#to_text) | The text of its file. |

### plan

```rust
fn plan(&self, motions: Arc<Motions>) -> Result<Arc<Plan>, GraphError>
```

Makes the graph ready for a model.

#### Errors

If the graph names something that the model does not have.

**Parameters**

- `motions`: [`Arc<Motions>`](motions.md)

**Returns** [`Result<Arc<Plan>, GraphError>`](plan.md)

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, GraphError>
```

Reads a `.agraph` file.

#### Errors

If it cannot be read or is not a graph.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, GraphError>`](grapherror.md)

### from_text

```rust
fn from_text(text: &str) -> Result<Self, GraphError>
```

The graph in a text.

#### Errors

If it is not one.

**Parameters**

- `text`: `&str`

**Returns** [`Result<Self, GraphError>`](grapherror.md)

### to_text

```rust
fn to_text(&self) -> String
```

The text of its file.

**Returns** `String`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
