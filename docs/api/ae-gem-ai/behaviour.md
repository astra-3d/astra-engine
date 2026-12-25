---
title: "Behaviour"
description: "What somebody or something does when, as in its file, which is JSON and ends in .abehaviour."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Behaviour

```rust
use ae_gem_ai::Behaviour;
```

What somebody or something does when, as in its file, which is JSON and ends in
`.abehaviour`.

```rust
use ae_gem_ai::mind::Behaviour;

let guard = Behaviour::from_text(
    r#"{
        "values": [{ "name": "life", "first": 10 }],
        "states": [
            { "name": "Walk", "does": [{ "do": "wander", "radius": 8 }] },
            { "name": "Fight" },
            { "name": "Chase", "inside": "Fight", "does": [{ "do": "go to", "to": "enemy" }] },
            { "name": "Rest", "inside": "Fight", "does": [{ "do": "wait", "seconds": 1 }] }
        ],
        "ways": [
            { "from": ["Walk"], "to": "Fight", "when": [{ "on": "enemy" }] },
            { "from": ["Fight"], "to": "Walk", "when": [{ "off": "enemy" }] },
            { "from": ["Chase"], "to": "Rest" },
            { "from": ["Rest"], "to": "Chase" }
        ]
    }"#,
);
assert!(guard.is_ok());
```

## Fields

### values

[`Vec<Own>`](own.md)

What it remembers.

### begins

[`Begins`](begins.md)

How it chooses the first of the outermost states.

### states

[`Vec<State>`](state.md)

All states, also those inside of others.

### ways

[`Vec<Way>`](way.md)

The first one in the list that can be gone is taken. Those of an outer state come before
those of the states inside of it.

### at

`Option<[f32; 2]>`

Where an editor shows the ways that begin in every state.

## Functions

| Name | What it does |
|---|---|
| [`read`](#read) | Reads a `.abehaviour` file. |
| [`from_text`](#from_text) | The behaviour in a text. |
| [`to_text`](#to_text) | The text of its file. |
| [`state`](#state) | The state with a name. |
| [`whole`](#whole) | Puts the states of other files into those that name them. |

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, MindError>
```

Reads a `.abehaviour` file.

#### Errors

If it cannot be read or is no behaviour.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, MindError>`](minderror.md)

### from_text

```rust
fn from_text(text: &str) -> Result<Self, MindError>
```

The behaviour in a text.

#### Errors

If it is none.

**Parameters**

- `text`: `&str`

**Returns** [`Result<Self, MindError>`](minderror.md)

### to_text

```rust
fn to_text(&self) -> String
```

The text of its file.

**Returns** `String`

### state

```rust
fn state(&self, name: &str) -> Option<&State>
```

The state with a name.

**Parameters**

- `name`: `&str`

**Returns** [`Option<&State>`](state.md)

### whole

```rust
fn whole(
    self,
    load: &dyn Fn(&str) -> Result<Self, MindError>,
) -> Result<Self, MindError>
```

Puts the states of other files into those that name them. Their names begin with the name
of that state, such as `Fight/Chase`, and values with the same name are the same.

#### Errors

If a file cannot be read, or if one is inside of itself.

**Parameters**

- `load`: [`&dyn Fn(&str) -> Result<Self, MindError>`](minderror.md)

**Returns** [`Result<Self, MindError>`](minderror.md)

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
