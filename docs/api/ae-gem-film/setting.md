---
title: "Setting"
description: "A setting of a part that changes, such as how bright a lamp is."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Setting

```rust
use ae_gem_film::Setting;
```

A setting of a part that changes, such as how bright a lamp is.

## Fields

### part

`String`

The key of the part, or `object` as in [`SEEN`](index.md#seen).

### key

`String`

The key of the setting.

### keys

[`Vec<Set>`](set.md)

Its values.

## Functions

### at

```rust
fn at(&self, time: f32) -> Option<Value>
```

The value at a time. None without keys.

**Parameters**

- `time`: `f32`

**Returns** [`Option<Value>`](../ae-scene/value.md)

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
