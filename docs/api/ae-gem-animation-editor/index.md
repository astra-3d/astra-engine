---
title: "ae-gem-animation-editor"
description: "The panel of the editor for animation graphs: states, ways, movements, moments and a preview."
source: "gems/animation/editor"
generated: true
---

# ae-gem-animation-editor

The panel "Animation" of the editor.

It opens `.agraph` files: states as cards, ways as wires, the movements of the model, a
timeline with moments, and a character that shows at once what a change does. While a game
runs, the cards show what the selected character does, and changes arrive there too.

```rust
let project = ae_editor::Project::new("my-game", astra_engine_client::prelude::App::new)
    .panel(ae_gem_animation_editor::panel());
```

## Functions

### panel

```rust
fn panel() -> Panel
```

The panel, for `Project::panel`.

**Returns** [`Panel`](../ae-editor/panel.md)
