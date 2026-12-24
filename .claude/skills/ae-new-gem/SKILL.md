---
name: ae-new-gem
description: How to create or change a gem in Astra Engine, including its crates, the Gem contract, ordering, tests and network behaviour. Use when adding a feature as a gem or reviewing one.
---

# Writing a gem

`gems/diagnostics` is the smallest complete example. "Gems" in `PROJECT.md` has the contract and the planned list.

## Shape

```
gems/<name>/
├── shared/   ae-gem-<name>          runs on a server
├── client/   ae-gem-<name>-client   drawing, sound
└── editor/   ae-gem-<name>-editor   panels
```

Make only the crates the gem needs. Never use a Cargo feature for a side: features merge across a build and would bring the renderer into a server. The layering test finds gems by their folder and treats every name without `-client` or `-editor` as server code.

## Contract

```rust
use astra_engine::prelude::*;

pub struct WaterGem { pub quality: Quality }

impl Gem for WaterGem {
    fn info(&self) -> GemInfo { gem_info!() }
    fn requires(&self, needs: &mut Requirements) { needs.gem::<TerrainGem>(); }
    fn build(&self, app: &mut App) { app.add_systems(FixedUpdate, update_waves); }
}
```

- Depend on `astra-engine`, or `astra-engine-client` in a `-client` crate, and on other gems. Never on `ae-*` engine crates.
- Panels: an `-editor` crate also depends on `ae-editor` and offers `pub fn panel() -> Panel`; see `gems/animation/editor`. Test it with `ae_editor::read_window`.
- Drawing: add passes to `RenderGraph` in the `RenderStartup` schedule, placed with `after` and `before`.
- Name required gems in `requires`. Adding a gem inside `build` is an error.
- `build` runs once per region, on any thread. Keep state in resources and components. No `static`, no sockets or threads started per call.
- Do not rely on the order in which gems were added. Order systems with `.before`, `.after` and public system sets.
- Export a `SystemSet` when others may need to run before or after your work.
- Never set an executor. For heavy loops use `par_iter`.
- Write to a component only when its value changes, or change detection and later replication see a change every tick.
- Simulation uses `TickTime::delta`, never the clock.

## A gem is finished when

1. A test runs it with `App::new()`, `add_gem` and `run_ticks`, and checks the world.
2. It has a benchmark if it does work every tick; see `ae-performance`.
3. A steady tick does not allocate.
4. Its crate docs have a `# Network` section that says what replicates and persists, even if nothing does.
5. It appears in the gem table of `PROJECT.md`.
