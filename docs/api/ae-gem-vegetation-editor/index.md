---
title: "ae-gem-vegetation-editor"
description: "The mode of the editor for plants: painting them, and rules by which they grow."
source: "gems/vegetation/editor"
generated: true
---

# ae-gem-vegetation-editor

The mode "Vegetation" of the editor: it paints plants, and sets the rules by which they grow.

```rust
let project = ae_editor::Project::new("my-game", game).panel(ae_gem_vegetation_editor::panel());
```

## Network

Nothing here replicates or persists, apart from the files of the plants.

## Functions

### panel

```rust
fn panel() -> Panel
```

The mode with all tools, for `Project::panel`.

**Returns** [`Panel`](../ae-editor/panel.md)
