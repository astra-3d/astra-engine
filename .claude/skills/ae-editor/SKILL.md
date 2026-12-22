---
name: ae-editor
description: Working on the Astra Engine editor and with the Astra GUI framework (astra-gui). Use when changing ae-editor, adding editor panels to a gem, updating the Astra dependency, or when wgpu versions disagree.
---

# The editor and Astra

`ae-editor` is a library that each project builds with its own gems. Until M8 it stays a small window; do not build editing features early without the user asking.

## Astra

- Repository: https://github.com/astra-3d/astra-gui, facade crate `astra`. [Astra Terrain](https://github.com/astra-3d/astra-terrain) is the example of a full application; look there for how something is done.
- The dependency follows Astra's main branch and `Cargo.lock` holds the commit. `cargo update -p astra` moves it; run the gate and look at the window afterwards.
- To work on both at once, point `astra` in `crates/ae-editor/Cargo.toml` at a local checkout, `path = "<checkout>/crates/astra"`. Do not commit that.
- Use only its public API. If something is hard to express, the fix belongs in Astra, in its own repository and with its own rules.
- Take colours and sizes from the theme, never from literals.

## wgpu

Astra and the engine will share one GPU device, so there must be one `wgpu` in the tree:

```sh
cargo tree -p ae-editor -i wgpu
```

An error about several versions means that the projects have drifted apart. Upgrade both together.

## Checking

Tests build the interface with `Ui::with_theme` and look for text in `access_tree()`, without a window. One test draws offscreen; it skips without a GPU unless `AE_REQUIRE_GPU` is set, and a skipped test proves nothing about drawing. For anything visible, also open it:

```sh
cargo run -p ae-editor --example editor
```
