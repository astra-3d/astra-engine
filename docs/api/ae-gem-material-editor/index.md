---
title: "ae-gem-material-editor"
description: "The panel of the editor for materials: nodes, their values, and a preview."
source: "gems/material/editor"
generated: true
---

# ae-gem-material-editor

The panel "Material" of the editor, and the panel "Paint" with the brush.

It opens `.amaterial` files. A graph is shown as cards and wires, with the values of the card
that is selected beside it. A file that only has other values than another one shows those. A
preview shows every change at once, and so does a game that runs.

```rust
use ae_gem_material_client::MaterialGem;
use astra_engine_client::prelude::*;

let game = || {
    let mut app = App::new();
    app.add_gem(MaterialGem);
    app
};
let project = ae_editor::Project::new("my-game", game)
    .panel(ae_gem_material_editor::panel())
    .panel(ae_gem_material_editor::paint());
```

## Functions

### paint

```rust
fn paint() -> Panel
```

The panel with the brush, for `Project::panel`.

**Returns** [`Panel`](../ae-editor/panel.md)

### panel

```rust
fn panel() -> Panel
```

The panel, for `Project::panel`.

**Returns** [`Panel`](../ae-editor/panel.md)
