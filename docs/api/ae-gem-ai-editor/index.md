---
title: "ae-gem-ai-editor"
description: "The panel of the editor for behaviours: states inside of states, ways, tasks, and what goes on in a game."
source: "gems/ai/editor"
generated: true
---

# ae-gem-ai-editor

The panel "Behaviour" of the editor.

It opens `.abehaviour` files. States are cards, those with others inside are boxes around
them, and ways are arrows. While a game runs, the cards show in which states somebody is, how
many are in each, and which ways were gone last and why. What is changed goes on in the game at
once.

```rust
use ae_gem_ai::AiGem;
use astra_engine_client::prelude::*;

let game = || {
    let mut app = App::new();
    app.add_gem(AiGem);
    app
};
let project = ae_editor::Project::new("my-game", game).panel(ae_gem_ai_editor::panel());
```

## Functions

### panel

```rust
fn panel() -> Panel
```

The panel, for `Project::panel`.

**Returns** [`Panel`](../ae-editor/panel.md)
