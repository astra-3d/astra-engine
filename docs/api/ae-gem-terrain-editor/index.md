---
title: "ae-gem-terrain-editor"
description: "The mode of the editor for land: making it, shaping it, and painting its layers."
source: "gems/terrain/editor"
generated: true
---

# ae-gem-terrain-editor

The mode "Terrain" of the editor: it makes land, shapes it, and paints its layers.

```rust
let project = ae_editor::Project::new("my-game", game).panel(ae_gem_terrain_editor::panel());
```

## Network

Nothing here replicates or persists, apart from the files of the land.

## Functions

### panel

```rust
fn panel() -> Panel
```

The mode with all tools, for `Project::panel`.

**Returns** [`Panel`](../ae-editor/panel.md)
