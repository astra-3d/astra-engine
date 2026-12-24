---
title: "Interface"
description: "The interface for Me."
kind: "trait"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/interface.rs"
generated: true
---

# Interface

```rust
use ae_gem_ui_client::Interface;
```

The interface for [`Me`](../ae-script/me.md). What does not fit an object does nothing.

## What it needs

| Name | What it does |
|---|---|
| [`write`](#write) | Changes what a text, a button or a switch says: `me.write(format!("Score: {score}"))`. |
| [`written`](#written) | What it says. |
| [`value`](#value) | How much a bar shows, or what a slider is set to. |
| [`set_value`](#set_value) | Changes how much a bar shows, or what a slider or a switch is set to. |
| [`set_enabled`](#set_enabled) | Lets a button be clicked, or not. |
| [`focus`](#focus) | Lets the player go on from this button, slider or switch with the arrow keys and Enter, or with a gamepad. |

### write

```rust
fn write(&mut self, text: impl Into<String>)
```

Changes what a text, a button or a switch says: `me.write(format!("Score: {score}"))`.
Doing it in each frame costs nothing as long as it says the same.

**Parameters**

- `text`: `impl Into<String>`

### written

```rust
fn written(&self) -> &str
```

What it says.

**Returns** `&str`

### value

```rust
fn value(&self) -> f32
```

How much a bar shows, or what a slider is set to. A switch has 1 for on and 0 for off.

**Returns** `f32`

### set_value

```rust
fn set_value(&mut self, value: f32)
```

Changes how much a bar shows, or what a slider or a switch is set to. No script is told,
as only the player does that.

**Parameters**

- `value`: `f32`

### set_enabled

```rust
fn set_enabled(&mut self, enabled: bool)
```

Lets a button be clicked, or not. It is pale while it is off.

**Parameters**

- `enabled`: `bool`

### focus

```rust
fn focus(&mut self)
```

Lets the player go on from this button, slider or switch with the arrow keys and Enter, or
with a gamepad. Do it when a menu opens. A click ends it.
