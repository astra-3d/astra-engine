# Astra Engine

A 3D game engine in pure Rust for large, persistent, online worlds: a small core and optional gems.

Read `PROJECT.md` first: goals, principles, roadmap, decision log and open items. `docs/architecture.md` describes what is built.

## Commands

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo bench -p ae-app                          # what a tick costs
# a project that uses this checkout, from the folder above it:
cargo run --manifest-path astra-engine/crates/ae-cli/Cargo.toml -- new my-game --engine astra-engine
cargo run --release -p ae-editor --example editor   # the editor window
```

The first three must pass before a commit.

## Rules that are easy to break

- **No game in here.** Nothing may know about a particular game.
- **Layering.** `crates/astra-engine/tests/layering.rs` enforces the table in `docs/architecture.md`. If it rejects a dependency, move the code; do not edit the table to make a change fit.
- **The server never sees the GPU.** Client and editor parts of a gem are separate crates, not Cargo features.
- **Gems get no private doors.** They depend on `astra-engine` only. If one needs an internal, the API is missing something.
- **State lives in the world.** `Gem::build` runs once per region, so no `static` and no state in the gem.
- **Dependencies.** Add a crate only in the milestone that needs it, with `cargo add`, and record why in the decision log. `bevy_ecs` is pinned and never upgraded during a milestone.
- **GUI.** The editor uses Astra's public API. If something is hard to express, fix it in Astra.
- **Claims.** A performance number is a target until a benchmark here measures it. Name the benchmark and the machine.
- **Unsafe** is denied. A module that needs it opts in and explains each block.

## Skills

| Skill | Use it when |
|---|---|
| `ae-architecture` | Deciding where code belongs, adding a crate or a dependency |
| `ae-new-gem` | Creating or changing a gem |
| `ae-performance` | Working on a hot path, adding a benchmark, claiming a number |
| `ae-brainstorm` | An optimisation or design question has no clear answer |
| `ae-editor` | Working on the editor or anything that uses Astra |
| `ae-check` | Before every commit |
