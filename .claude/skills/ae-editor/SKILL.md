---
name: ae-editor
description: Working on the Astra Engine editor and with the Astra GUI framework (astra-gui). Use when changing ae-editor, adding editor panels to a gem, updating the Astra dependency, or when wgpu versions disagree.
---

# The editor and Astra

`ae-editor` is a library that each project builds with its own gems. The user asked for it early, in December 2026. `docs/architecture.md` says how it works.

## The look

- It is exactly that of Astra VFX. Colours, fonts and icons are in `src/look.rs`; change them there, and only together with the tool.
- The arrangement follows Unity: few panels, one way to do a thing.
- Every change to a scene goes through `Document`, or undo misses it.
- A gem describes a part with `App::add_part` and gets its fields in the inspector for free.

## Scripts

- `code.rs` has the files, `build.rs` runs cargo, `relay.rs` changes over to the new program. `docs/architecture.md` says how they work together.
- `scripts/mod.rs` of a project is written by the editor. Never change it by hand.
- Whatever a person sets in the window must be in `relay::State` or in the layout, or it is lost when a script is saved.
- After a change to the change-over, run the example without `--screenshot` and save scripts that work, that have a mistake, and that panic in the value of a field.

## Astra

- Repository: https://github.com/astra-3d/astra-gui, facade crate `astra`. [Astra Terrain](https://github.com/astra-3d/astra-terrain) is the example of a full application; look there for how something is done.
- The dependency follows Astra's main branch and `Cargo.lock` holds the commit. `cargo update -p astra` moves it; run the gate and look at the window afterwards.
- To work on both at once, point `astra` in `crates/ae-editor/Cargo.toml` at a local checkout, `path = "<checkout>/crates/astra"`. Do not commit that.
- Use only its public API. If something is hard to express, the fix belongs in Astra, in its own repository and with its own rules.
- Take colours and sizes from the theme or `look.rs`, never from literals.

## wgpu

Astra and the engine share one GPU device, so there must be one `wgpu` in the tree:

```sh
cargo tree -p ae-editor -i wgpu
```

An error about several versions means that the projects have drifted apart. Upgrade both together.

## Checking

Tests build the interface with `Ui::with_theme` and look for text in `access_tree()`, without a window. `src/tests.rs` uses the whole window with pointer and keys. For anything visible, also look at a picture of it, and open it:

```sh
cargo run --release -p ae-editor --example editor -- --screenshot editor.png --select Lamp
cargo run --release -p ae-editor --example editor
```
