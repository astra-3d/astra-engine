---
name: ae-architecture
description: Crate layers and ownership in Astra Engine. Use when deciding which crate new code belongs in, whether something is core or a gem, when adding a crate or an external dependency, or when the layering test fails.
---

# Where code belongs

Read `docs/architecture.md` for what exists and "Architecture" in `PROJECT.md` for the planned crates.

## Core or gem

It belongs in the core only if a headless server and a full client both need it, or if several gems cannot work without sharing it. Everything else is a gem. When unsure, make it a gem: moving code into the core later is easier than removing it.

## Which crate

| The code needs | Crate |
|---|---|
| Nothing of the engine | `ae-core` |
| Only the ECS | `ae-ecs`, and only to re-export; it is not a wrapper |
| Gems, schedules, the run loop | `ae-app` |
| The GPU, a window or audio | A layer 5 crate or a `-client` crate, never one a server contains |
| Several gems | The shared crate of the gem that owns the concept |

## When the layering test fails

The code is probably in the wrong crate. Move it down, or split off the part that needs the higher layer. Changing the table is an architecture decision: ask the user, then change `layering.rs`, `docs/architecture.md` and the decision log in one commit.

## Adding a crate

1. Check that a module in an existing crate is not enough, and that the current milestone needs it.
2. Copy the shape of a neighbour's `Cargo.toml`: everything inherited from the workspace, `[lints] workspace = true`.
3. Start `lib.rs` with one sentence, then `# Owns` and `# Does not own`.
4. Add it to the layering table, to `docs/architecture.md`, to `default-members` unless it pulls in graphics, and to the facade if games need it.

## Adding a dependency

- Only in the milestone that needs it, with `cargo add`. Never write a version from memory.
- Check that its licence fits `MIT OR Apache-2.0`, and turn off default features that are not needed.
- Name every feature the code relies on. Features merge across a build, so a missing one can seem to work.
- Record the reason in the decision log in `PROJECT.md`.
