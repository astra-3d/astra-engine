---
title: "Field"
description: "A line of text that the player writes, such as a name."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Field

```rust
use ae_gem_ui_client::Field;
```

A line of text that the player writes, such as a name. Scripts are told with
`on_write` and
`on_enter`.

An entity that gets it also gets `Place, Shaped`.

## Fields

### text

`String`

What is written in it.

### hint

`String`

Shown while nothing is written.

### size

`f32`

How large the letters are.

### ink

`[f32; 4]`

The colour of the letters.

### color

`[f32; 4]`

The colour behind them.

### round

`f32`

The radius of its corners.

### most

`u32`

How many letters there is room for. 0 is without an end.

### is_off

`bool`

Whether nothing can be written for now.

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
