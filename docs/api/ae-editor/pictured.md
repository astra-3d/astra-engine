---
title: "Pictured"
description: "Puts an icon before the name of an entry of a menu."
kind: "trait"
package: "ae-editor"
source: "crates/ae-editor/src/look.rs"
generated: true
---

# Pictured

```rust
use ae_editor::Pictured;
```

Puts an icon before the name of an entry of a menu.

## What it needs

### icon

```rust
fn icon(self, icon: Icon) -> Self
```

Puts an icon there, in the colour of the text.

**Parameters**

- `icon`: [`Icon`](icon.md)

**Returns** `Self`

### icon_in

```rust
fn icon_in(self, icon: (Icon, Color)) -> Self
```

The same in a colour of its own.

**Parameters**

- `icon`: [`(Icon, Color)`](icon.md)

**Returns** `Self`
