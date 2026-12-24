---
title: "ae-gem-film-editor"
description: "The panel of the editor for films: cameras, shots, movements, sounds and effects on a timeline."
source: "gems/film/editor"
generated: true
---

# ae-gem-film-editor

The panel "Film" of the editor.

It opens `.afilm` files. The scene that is open is seen beside a timeline with cameras, shots,
characters, sounds, effects and marks. Whatever is chosen is moved and turned in the picture,
and gets a key at the time that is shown.

```rust
let project = ae_editor::Project::new("my-game", astra_engine_client::prelude::App::new)
    .panel(ae_gem_film_editor::panel());
```

The game needs the gem of `ae-gem-film-client` for it.

## Functions

### panel

```rust
fn panel() -> Panel
```

The panel, for `Project::panel`.

**Returns** [`Panel`](../ae-editor/panel.md)
