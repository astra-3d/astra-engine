---
title: "Sketch"
description: "The lines that scripts have drawn."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/sketch.rs"
generated: true
---

# Sketch

```rust
use astra_engine::script::Sketch;
```

The lines that scripts have drawn. It is only there if somebody shows them, as the editor
does. In a finished game nobody does, and drawing costs next to nothing.

## Fields

### selected

`Vec<Entity>`

What is selected, for scripts that draw more on that. Whoever shows the lines sets it.

## Functions

### lines

```rust
fn lines(&self) -> Vec<SketchLine>
```

All lines of this moment.

**Returns** [`Vec<SketchLine>`](sketchline.md)

## Traits

`Component`, `Debug`, `Default`, `Resource`
