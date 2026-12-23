---
name: ae-check
description: The checks that must pass before committing to Astra Engine, and the commit conventions. Use before every commit, when CI fails, or when asked to verify the workspace.
---

# Checking and committing

## The gate

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo build --workspace --all-features 2>&1 | grep -c warning   # expect 0
```

- `cargo test` without `--workspace` leaves out the editor. It is for quick rounds, not for the gate.
- Two tests build whole projects in `target/tmp`; only their first run is slow.
- `cargo fmt` does not reach `tests/outside`. After editing it, run `cargo fmt --all` inside that folder.
- "skipping GPU test" in the output means that drawing was not checked.

## When something fails

- **Clippy.** Fix the cause. `#[allow]` needs a comment that says why the lint is wrong here.
- **Layering.** See `ae-architecture`. Do not edit the table to get a green run.
- **Allocations.** Something in a tick allocates. Find it before raising the warm-up.
- **`outside` or `new`.** The public API changed. Update the fixture or the templates in `crates/ae-cli/templates`, and mention the break in the commit.
- **A test you did not touch.** Find out why. Never weaken or skip a test to pass.

## Documents

After a change of a public type or its comment, run `cargo run -p ae-cli -- docs` and commit `docs/api` with it. Do it in a clean checkout if others have unfinished work in this one. Update `docs/manual` when people have to do something in another way.

Update `docs/architecture.md` when the structure changes, and `PROJECT.md` when a decision is made, an open item is resolved or a milestone moves.

## Commits

- Commit each finished step to `main`, with the gate passing at every commit, and push it. The project owner wants no pull requests. Then look at CI: it is the only check on Windows and Linux.
- Conventional Commits, with the crate's short name as scope: `feat(app): …`, `fix(cli): …`, `perf(ecs): …`, `docs: …`.
- The subject says what changed, the body why. A `perf` commit states the benchmark and the figures before and after.
