# Astra Engine

Astra Engine is a 3D game engine in pure Rust for large, persistent, online worlds. It has a small core and a set of **gems**: optional packages such as water, terrain, multiplayer or audio that a project adds only when it needs them. Games are written in Rust, the same language as the engine. It builds natively for Windows, macOS and Linux. It is open source under MIT or Apache-2.0.

It is a separate project from the games made with it. Nothing in this repository may know about a particular game.

**Status:** M0 is done. M1 is built, and its test with 100,000 instances passes on macOS with a real GPU and in CI on Linux (Vulkan) and Windows (Direct3D 12). It is done once windowed runs on a real Windows and a real Linux machine confirm that. M2 is built: sector coordinates, terrain with its import and streaming, the strategic camera and picking. Both of its conditions are met on an M4; the M1 Pro, Windows and Linux machines are still to be measured. M4 has begun: light in a wide range with tone mapping, `atmosphere` with sky, skyboxes, sun, haze and exposure that follows the time of day, and `clouds` with weather and shade. M3 is built: the `net` and `replication` gems connect worlds, show entities smoothly within a budget, carry commands and predict what a player moves, `samples/skirmish` is a small game for several players, and in `samples/stroll` they walk around directly, from a town to rooms and back. One server runs many worlds on several threads, players move between them, and regions of one map have borders that nobody notices. The load test of M3 passes in CI on Linux with 500 simulated players, 100 ms each way and 2% loss. It is done once two people have played on such a server beside them. [docs/architecture.md](docs/architecture.md) describes what is built. Every number in this document is a target until a benchmark in this repository measures it.

## Contents

1. [Goals](#goals) and [non-goals](#non-goals)
2. [Principles](#principles)
3. [Architecture](#architecture)
4. [Gems](#gems)
5. [Gameplay code in Rust](#gameplay-code-in-rust)
6. [Large worlds](#large-worlds)
7. [Rendering](#rendering)
8. [Multiplayer and servers](#multiplayer-and-servers)
9. [Assets and tools](#assets-and-tools)
10. [Performance](#performance)
11. [Platforms](#platforms)
12. [Testing](#testing)
13. [Roadmap](#roadmap)
14. [Risks](#risks)
15. [Decision log](#decision-log)
16. [Open items](#open-items)

## Goals

1. **Worlds without a fixed edge.** A world is a sparse set of sectors. New sectors can be created while the servers are running, and precision is the same at any distance from the origin.
2. **Online from the start.** The server is authoritative, runs without a GPU or a window, and is built from the same gameplay crates as the client.
3. **Outdoor scenes seen from above.** Wide views of terrain, forest, towns and sea, from a high camera down to close range, with no loading screen between them.
4. **Pay only for what you use.** A gem that is not listed is not compiled, not shipped and costs nothing at run time.
5. **Fast by design and kept fast.** Budgets are written down, measured by benchmarks and guarded against regressions.
6. **One language.** Engine, gems, gameplay, server and tools are Rust. Shaders are WGSL.
7. **Others can extend it.** A gem written outside this repository has the same access as one written inside it.

## Non-goals

- A visual scripting language or an embedded scripting language in the core.
- Consoles and mobile. Nothing should make them impossible, but nothing is built for them.
- The web, for now. [Platforms](#platforms) gives the reasons and the condition for looking again.
- Photorealism that needs hardware ray tracing.
- Ready-made art. Gems supply systems and data formats; trees, buildings, characters and textures belong to the project.
- Accounts, payments and chat services. The engine provides the points where they connect.

## Principles

1. **The core is what every game needs.** Something belongs in the core only if a headless server and a full client both need it, or if several gems cannot work without sharing it. Everything else is a gem.
2. **Our gems get no private doors.** Gems in this repository use only public API. If one needs an internal, the API is missing something.
3. **The server never sees the GPU.** Simulation crates cannot depend on rendering, windowing or audio. A test enforces it.
4. **Cost follows change.** What does not move, change or become visible should cost next to nothing on the CPU and send nothing over the network.
5. **The GPU decides what to draw.** The CPU describes the scene once and then sends changes. Culling and level of detail run in compute.
6. **No hitches.** Loading, decoding, generation and pipeline creation never block a frame. A steady 60 frames per second is worth more than a higher average with spikes.
7. **Never trust the client.** The server validates every command and sends a client only what that player is allowed to know.
8. **Data survives code.** Saved worlds and assets carry versions, and there is a tested way forward from every released version.
9. **Claims need proof.** A performance claim names the benchmark, the machine and the settings.

## Architecture

### Layers

A crate may depend only on layers above it in this table. A test reads the Cargo metadata and enforces it.

| Layer | Crate | Owns | Server |
|---|---|---|---|
| 1 | `ae-core` | Ids, world coordinates, time, tasks, configuration, logging, profiling scopes | yes |
| 2 | `ae-ecs` | Entities, components, systems, type registry, change detection | yes |
| 3 | `ae-app` | `App`, the `Gem` trait, schedules, fixed tick, run loop, headless runner | yes |
| 4 | `ae-asset` | Handles, asynchronous loading, packs, hot reload | yes |
| 4 | `ae-world` | Sectors, streaming, spatial index, hierarchy and transforms | yes |
| 5 | `ae-platform` | Windows, input devices, gamepads, display settings | no |
| 5 | `ae-render` | GPU device, render graph, GPU scene, materials, lights, cameras, post-processing | no |
| 6 | `gems/*` | Optional features, see [Gems](#gems) | per crate |
| 7 | `astra-engine` | Facade: what games and shared gem crates use | yes |
| 7 | `ae-script` | Scripts: behaviour for single objects | no |
| 8 | `astra-engine-client` | Facade for programs with a window: adds platform and renderer | no |
| 9 | `ae-pipeline`, `ae-cli`, `ae-editor` | Asset compiler, command line, editor | tools |

The prefix is `ae-` because the Astra GUI framework already uses `astra-core`, `astra-render` and similar names, and both sets can appear in one dependency tree.

### Entity component system

The engine uses `bevy_ecs` on its own, without the rest of Bevy, re-exported through `ae-ecs`.

- It provides fast archetype storage, parallel scheduling, change detection, relationships and reflection. Writing an equivalent would delay everything that makes this engine different.
- Checked on 2026-12-22: version 0.20.1, MIT or Apache-2.0. With the features `std`, `multi_threaded` and `debug` it resolves to 64 packages, none of them Bevy's renderer or application layer. Its reflection is a feature of its own, to be turned on when scenes or the editor need it.
- The cost is that Bevy makes breaking releases regularly. The version is pinned, upgraded deliberately, and never during a milestone.
- Gameplay code imports from `ae-ecs`, so most upgrades stay in one crate. This is not a full abstraction: the query and system API is Bevy's.

### Frame and tick

Simulation and rendering are separate.

- **Simulation** runs at a fixed rate, 20 ticks per second by default. A project can choose another rate.
- **Rendering** runs at the display rate and interpolates between the last two ticks.
- **Extraction** copies changed render data from the simulation to the render world. Rendering frame *N* overlaps with simulating frame *N + 1*.
- **Background work** such as decoding, meshing and path finding runs on a task pool with priorities and a time budget per frame.

A server runs the same schedule without the last three render stages: extraction, preparation and drawing.

### External dependencies

A dependency is added in the milestone that needs it, with `cargo add`, and its reason goes in the decision log. Current candidates:

| Need | Candidate | Note |
|---|---|---|
| GPU | `wgpu` 31 | Metal, Direct3D 12, Vulkan. Must match Astra's version, see [Tools](#editor) |
| Windowing | `winit` 0.30 | In use, the same version as Astra; 0.31 is in beta |
| Math | `glam` 0.33 | In use |
| ECS | `bevy_ecs` 0.20 | See above |
| Transport | `quinn` | QUIC |
| Physics | `rapier3d` | Only inside the physics gem |
| Audio | `kira` | Only inside the audio gem |
| Mesh processing | `meshopt` | Only in the asset compiler |
| Embedded storage | `redb` | Development and single-server worlds |
| Server storage | PostgreSQL through `sqlx` | Production worlds |

## Gems

A gem is a package that adds a feature to a project: systems, components, render passes, asset types, editor panels, or any mix of these. The idea comes from O3DE. The mechanism is different, because Cargo already does most of the work.

| | O3DE | Astra Engine |
|---|---|---|
| A gem is | A folder with `gem.json` and CMake targets | One to three Cargo crates in a folder |
| Enabled by | Project configuration | A line in `Cargo.toml` and a line in the `App` |
| Dependencies | `gem.json` and `CMakeLists.txt` | `Cargo.toml` |
| Loaded as | Dynamic libraries, or static in a monolithic build | Always linked statically |

Rust has no stable binary interface, so gems are distributed as source. In return, calls into gems can be inlined and unused code is removed at link time.

### Shape

```
gems/water/
├── shared/     ae-gem-water          components, settings, wave function; runs on a server
├── client/     ae-gem-water-client   render passes, shaders
└── editor/     ae-gem-water-editor   panels and tools
```

A gem has only the crates it needs. Sides are separate crates and not Cargo features. Cargo merges features across everything built together, so a feature named `client` could silently pull the renderer into a server.

### Contract

This is the intended shape, not final API:

```rust
pub struct WaterGem {
    pub quality: WaterQuality,
}

impl Gem for WaterGem {
    fn info(&self) -> GemInfo {
        gem_info!() // name and version from Cargo.toml
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<TerrainGem>();
    }

    fn build(&self, app: &mut App) {
        app.register::<WaterBody>()
            .add_systems(FixedUpdate, update_waves);
    }
}
```

A project chooses its gems in code. The compiler checks that they exist, and the application checks requirements at start:

```rust
fn main() -> AppExit {
    App::new()
        .add_gem(ClientGem::default())
        .add_gem(TerrainGem::default())
        .add_gem(WaterGem { quality: WaterQuality::High })
        .add_gem(MyOwnGem)
        .run()
}
```

Rules for every gem:

1. **Missing requirements are reported at start**, all together, with the line to add for each.
2. **Order does not matter.** The application sorts gems by their requirements before building them.
3. **Gems share types, not internals.** A gem may use the shared crate of another gem. Optional cooperation sits behind a Cargo feature in the gem that wants it.
4. **Render passes attach to named points** in the render graph, such as "after opaque". A gem never edits another gem's pass.
5. **Costs are visible.** The engine wraps each gem's systems and passes in a profiler scope, so the profiler shows time per gem without extra work by its author.
6. **A gem states its network behaviour.** Components that replicate or persist say so where they are registered.

Gems are native code with the full rights of the program. They are not sandboxed, and the documentation must say so wherever it describes installing one.

### Planned gems

| Gem | Provides | Milestone |
|---|---|---|
| `diagnostics` | Logs tick times and time per gem | M0 |
| `strategic-camera` | A camera that looks down on the world: pan, drag, turn, zoom towards the pointer | M2 |
| `terrain` | Height-field terrain, material layers from masks, holes, import from Astra Terrain | M2 |
| `vegetation` | Plants and rocks by the million, painted or grown by rules, and their mode in the editor | started before M5 |
| `net` | QUIC transport, sessions, channels, protocol versions | M3 |
| `replication` | Entity replication, areas of interest, interpolation, prediction | M3 |
| `status` | A page with health and metrics of a server | M3 |
| `lobby` | Where players gather before a match, and simple matchmaking | After M3 |
| `atmosphere` | Sky, skyboxes, sun, fog, time of day | M4 |
| `clouds` | Clouds with a volume, weather, cloud shadows and shafts of light | M4 |
| `water` | Open sea with its bed, shores, foam, lakes, rivers, wakes, and floating (`FloatGem`, optional) | M4 |
| `bounce` | Light that comes from other surfaces, near the camera: streets, rooms, caves, lamps | After shadows |
| `vegetation` | Dense trees and grass, wind, impostors | M5 |
| `animation` | Skeletons, clips, graphs, feet on the ground, crowds. The [plan](docs/animation.md) has eight stages | built |
| `material` | Materials made of nodes, each graph with a shader of its own. The [plan](docs/materials.md) has six stages | in work |
| `film` | Films: cameras, characters, settings, sounds and effects on one timeline, with a panel in the editor | built |
| `navigation` | Path finding on tiles with jumps that are marked or found, ladders, doors and lifts, areas, avoidance, patrol and flight, for characters of `physics`. Open water later | started before M5 |
| `ai` | Sight, hearing and memory of characters, plans that decide what they do, squads, high and low cover, formations, danger, and a director that leads how hard a game is, for `physics` and `navigation` | in work |
| `roads` | Roads, rivers and borders as splines projected on terrain | M5 |
| `persistence` | Durable world state, journal, migrations | M6 |
| `worldgen` | Creating sectors at run time from a project's generator | M6 |
| `ui` | Game interface as parts of scenes, drawn with Astra: texts, buttons, panels, bars, sliders, switches, text fields, pictures and lists that scroll, on the screen or over things | built |
| `audio` | Sounds at places, music, groups with their own volume. Only the loudest voices are mixed. No echo and no walls yet | built |
| `vfx` | Particles, trails and lightning from Astra VFX, also as a part of scenes. Decals later | M7 |
| `physics` | Rigid bodies and collision through Rapier. Characters that walk, and joints. Land is solid with `ae-gem-terrain` | started before M5 |
| `cluster` | One world across several server processes | M9 |

Ray casts, overlap tests and picking are in `ae-world`, so a project that needs only these does not need the physics gem.

### Tools for gem authors

- `ae gem new <name>` creates a gem with an example, a test and a benchmark.
- `ae gem check` verifies the rules above, that the shared crate builds without the renderer, and that the gem builds alone.
- A template repository shows a gem maintained outside this one.

Gems can come from crates.io, a Git repository or a local folder. A gem states the engine versions it supports through its ordinary Cargo dependency.

## Gameplay code in Rust

Gameplay is ordinary Rust: components are structs and systems are functions.

```rust
#[derive(Component, Replicate, Persist)]
struct Health(u32);

fn regenerate(mut query: Query<&mut Health, With<Resting>>) {
    for mut health in &mut query {
        health.0 = (health.0 + 1).min(100);
    }
}
```

The known weakness of Rust here is waiting for the compiler. Behaviour of a single object can also be a script, a struct with `start`, `update` and `fixed_update` that is put on an object in the editor. It is Rust too and is compiled with the game. There are three answers, from fastest to slowest:

1. **Data reload.** Numbers, materials, shaders, scenes and tuning tables are assets. Changing one needs no compiler.
2. **Function hot patching** in development builds. It uses `subsecond` through Bevy's ECS and is an opt-in feature. A trial in M1 patched systems in the client and in the shared crate on macOS. It cannot change the layout of a struct.
3. **Restart with state.** When a patch is impossible, the engine saves the session, rebuilds, starts again and restores the scene and camera. The editor does this by itself when a script is saved.

Shipped builds contain no patching code. Sandboxed player mods, if a project wants them, would be a WebAssembly gem and not a second official way to write gameplay.

## Large worlds

### Terms

| Term | Meaning |
|---|---|
| **World** | A sparse map from sector coordinates to sectors. It has no size. |
| **Region** | A group of sectors owned by one server process at a time. The unit of authority. |
| **Sector** | A square of the world, 1,024 m by default. The unit of streaming, generation and storage. |
| **Tile** | A cell of the gameplay grid in a sector, for placement, ownership and path finding. Its size is set by the project. |
| **Patch** | A piece of terrain mesh. Its size on the ground depends on the distance to the camera. |

Tiles are for rules and patches are for drawing. They are kept apart so that a project can change its grid without touching how the ground looks.

### Position

A position is a sector coordinate, two `i32`, plus an `f32` offset in metres within the sector. The camera's sector is the origin for rendering, so the GPU always works with small numbers.

- With 1,024 m sectors, an offset has a precision better than 0.1 mm everywhere.
- The range is over four billion kilometres along each axis. A world will run out of storage first.
- Types keep a world position and a local offset apart, so mixing them does not compile.

### Growing while running

A sector is in one of four states:

```
absent ──▶ generating ──▶ live ◀──▶ dormant
```

- **Absent** sectors cost nothing. They do not exist in memory or storage.
- **Generating** runs in the background on the server. The project supplies the generator and decides where and when the world grows.
- **Live** sectors are simulated because someone or something is active there.
- **Dormant** sectors are saved and unloaded. Scheduled events can wake them.

**Generated land is frozen.** The result is stored as an asset and clients download it. Clients do not generate it again from a seed, for two reasons: floating-point results can differ between platforms, and an improved generator must not change land that already exists.

### Simulating a world that is mostly idle

A persistent world has far more content than activity. Three tools keep its cost tied to the activity:

- **Rates by formula.** A stock that grows at a constant rate is stored as amount, rate and time. It is computed when read and needs no tick.
- **Scheduled events.** Completions and arrivals sit in a durable queue ordered by time.
- **Simulation tiers.** Sectors that are observed or contested run at the full rate, and others at a lower rate or not at all. Systems declare which tiers they run in.

### Streaming on the client

Sectors load by distance, camera direction and speed, coarse data first. The coarsest level of the visible world is always resident, so a fast zoom or jump never shows a hole. Memory has fixed budgets per category and evicts by priority.

## Rendering

### Approach

- **API:** `wgpu`, with WGSL shaders.
- **Shading:** clustered forward with a depth prepass. One lighting path serves opaque, transparent and water surfaces, and its bandwidth use suits Apple's tile-based GPUs. M5 compares it with a visibility buffer in the dense scenes before the choice becomes final.
- **GPU scene:** instances, materials and meshes stay in GPU buffers. The CPU uploads only changes.
- **Culling:** compute shaders test instances and mesh clusters against the frustum and the previous frame's depth, then select a level of detail and write indirect draws.
- **Render graph:** passes declare what they read and write. The graph orders them, reuses memory between them and drops those whose output nobody uses.

What `wgpu` 31.0.1 allows, read from its source on 2026-12-22:

| Capability | Vulkan | Direct3D 12 | Metal | Consequence |
|---|---|---|---|---|
| Multi-draw with a fixed count | yes | yes | native from 512 draws, a loop below that | The main path. Culled draws get zero instances. |
| Multi-draw with a GPU count | yes | yes | no | Used only as an optimisation |
| Texture binding arrays | yes | yes | yes | Materials can use shared texture tables |
| Partially filled binding arrays | yes | yes | not listed | Fill empty slots with a placeholder |
| Mesh shaders | experimental | passthrough shaders only | passthrough shaders only | Not used |

### Features

| Area | Planned |
|---|---|
| Camera | Perspective, high strategic view and free view; smooth zoom across the whole range; edge and drag panning; following a target; limits set by the project |
| Level of detail | Continuous terrain detail, automatic mesh levels, impostors for distant objects, no visible popping |
| Lighting | Sun and moon, many small lights through clusters, sky light, image-based reflections |
| Shadows | Cascades fitted to a high camera, distant cascades cached and refreshed only when something changes |
| Atmosphere | Sky scattering, height and distance fog, cloud shadows, time of day |
| Water | Waves, depth colour, refraction, shore foam, wakes, and a cheap distant version |
| Post-processing | Exposure, bloom, tone mapping, colour grading, ambient occlusion, anti-aliasing, sharpening; later upscaling and depth of field |
| Overlays | Outlines, selection rings, paths, range areas and territory colours that follow the ground |
| Picking | Exact object and ground position under the pointer |

**Quality levels** scale resolution, shadow detail, vegetation density and effects. They never change what a player can see for the purposes of the rules.

**Pipeline creation** can stall a frame. Each project therefore keeps a list of the pipelines it uses, and the engine prepares them during loading. A pipeline created during play is logged as a defect.

## Multiplayer and servers

### Model

The server owns the state. Clients send **commands**, such as "move this unit there", and receive **state**. The engine does not use deterministic lockstep: it would require identical results on every platform, make joining a running world slow, and give every client the entire state.

| Step | What happens |
|---|---|
| Command | The client sends an intent with a sequence number |
| Validate | The server checks rights, limits and rules, and rejects or accepts |
| Simulate | The command takes effect in a tick |
| Select | Each client's area of interest and permissions decide which entities it may know |
| Send | Changes are packed by priority into that client's bandwidth budget |
| Show | The client interpolates; components marked for it are predicted and corrected |

### Transport

QUIC, through `quinn`. It gives encryption, reliable ordered streams and unreliable datagrams on one connection, and connections can survive a change of network address. Commands and important events use streams. Frequent state uses datagrams.

The handshake compares protocol versions and a hash of the replicated types. Mismatched builds are refused with a clear message.

### Areas of interest

Interest follows sectors, distance and the project's own rules, such as fog of war. An entity a player may not see is never sent, so a modified client cannot reveal it. Distant entities update less often, and large distant groups can be replaced with a summary.

### One world on many machines

Authority belongs to regions, and code is written for this from M3, long before M9 spreads regions over processes:

- Each region is its own ECS world. A process can host many and run them in parallel.
- Regions communicate only through messages, even in the same process.
- The neighbouring region gets read-only records of what is near a border, for its players to see. They are not entities there.
- An entity crosses a border through a transfer that a crash can neither lose nor duplicate.
- A directory records which process owns each region. Regions can move, for balance or before maintenance.

### Durability

- Components marked `Persist` are saved. Everything else can be rebuilt.
- Important changes go to a journal before the client is told they succeeded. Snapshots keep recovery short.
- Changes that must happen together, such as a trade, are one transaction.
- Saved types have versions and migrations. Tests load data from every released version.
- Storage sits behind a trait, with `redb` for development and PostgreSQL for production.

### Security and operation

- Rate limits per connection and per command type.
- Identity is a token checked by code the project provides.
- Decoders for network data are fuzzed.
- Metrics, structured logs, a health check and a clean shutdown that saves are part of the headless runner.
- Load-test clients are part of the `net` gem, so a project can test its server with many simulated players.

## Assets and tools

### Asset pipeline

Source files are compiled into fast-loading packs and are never read by a shipped game.

| Source | Becomes |
|---|---|
| glTF 2.0 | Optimised meshes with levels of detail, skeletons, animations, materials |
| PNG, TIFF, EXR | GPU-compressed textures with mipmaps |
| Astra Terrain export | Terrain sectors with height and material data |
| WGSL | Checked shaders with their variants |
| WAV, FLAC, OGG | Streamable audio |
| Text scenes and tables | Binary scenes and tables |

Outputs are addressed by the hash of their content. Unchanged inputs are not compiled again, packs share identical data, and a client can download only what it is missing. The same mechanism delivers sectors created while the game is running.

### Terrain from Astra Terrain

[Astra Terrain](https://github.com/astra-3d/astra-terrain) already exports tiles for other engines: 16-bit heights, 8-bit masks for ground types, objects as CSV, and a JSON manifest that gives each tile's corner. The `terrain` gem imports that format, exported for Godot, and compiles it into sectors. It takes the land and its masks. Materials, trees, walls and buildings remain the project's choice.

### Editor

The editor is an application built with the [Astra](https://github.com/astra-3d/astra-gui) GUI framework. It is a **library that each project builds into its own editor program**, together with that project's gems. The editor therefore knows the project's component types without loading foreign binaries, and gems add panels through the same `Gem` contract.

First version: scene view, entity tree, properties generated from types, asset browser, terrain and object placement, running the game inside the editor, undo for everything, and a profiler view.

Astra and the engine share one GPU device, so they must use the same `wgpu` version. The two projects upgrade together.

### Command line

| Command | Purpose |
|---|---|
| `ae new` | Create a project with server, client and shared crates |
| `ae run` | Build and run the client, the server or both |
| `ae cook` | Compile assets |
| `ae gem` | Create and check gems |
| `ae bench` | Run benchmarks and compare them with a baseline |
| `ae package` | Produce distributable builds |

## Performance

### Reference machines

| Role | Machine |
|---|---|
| Development | Apple M1 Pro, 16 GB, macOS |
| Typical player | To be chosen: Windows PC with a mid-range GPU |
| Minimum | To be chosen: six-year-old PC with 8 GB of memory |
| Server | To be chosen: Linux, 8 cores |

### Targets

All of these are targets. Three have been measured, on an M4. `flight`, with land alone: the longest frame took 7.4 ms, and there were no holes. `server-tick` and `bandwidth`, with a pretended network: 3.0 ms for the 99th percentile, and 32.0 KB/s.

| Benchmark | Content | Target |
|---|---|---|
| `overland` | High view, 200,000 trees, 2,000 buildings, 5,000 animated units, 500 lights | 60 fps at 2560 × 1440 on the M1 Pro; CPU at most 6 ms and GPU at most 12 ms, 99th percentile |
| `open-water` | Water to the horizon, 200 objects with wakes, broken coastlines | Same as above |
| `flight` | Crossing sectors at 1,000 m/s, 150 m over the ground, then a zoom out to 20 km and back in 3 s each | No frame over 20 ms, no visible holes |
| `idle-scene` | A large scene in which nothing changes | CPU at most 1.5 ms per frame |
| `client-memory` | `overland` after 30 minutes | At most 3 GB in total, no growth |
| `server-tick` | 10,000 moving entities, 500 connected clients, 8 cores | 99th percentile at most 25 ms of a 50 ms tick |
| `server-dormant` | 100,000 stored sectors, 100 live | Cost follows the live sectors, within 10% |
| `bandwidth` | One client in a busy area: 1,000 moving entities within 512 m | Average at most 32 KB/s |
| `empty-app` | Core only, no gems | Size and start time recorded; a new unused gem changes neither |

### How it stays fast

1. **A benchmark comes with the feature**, in the same milestone.
2. **Regressions fail.** `ae bench` compares with a stored baseline on a fixed machine. Shared CI runners are too variable for timing, so they check counts instead: draws, uploads, allocations and bytes sent.
3. **No allocation in a steady frame or tick.** After warm-up, a tick of one world allocates and reallocates nothing, and a test counts it. Handing work to threads may allocate per task, never per entity. In frames this covers the engine's own code: `wgpu` allocates when it records and submits.
4. **Profiling is always available** in development builds, on the CPU and GPU, per gem.
5. **Optimise what the profiler shows.** A change made for speed records the before and after figures.

## Platforms

| Platform | Graphics | Role |
|---|---|---|
| Windows 10 and 11, x86-64 | Direct3D 12, Vulkan | Client, server, editor |
| macOS on Apple silicon | Metal | Client, server, editor |
| Linux, x86-64 | Vulkan, on Wayland and X11 | Client, server, editor |
| Linux, ARM64 | none | Server |

Continuous integration builds and tests all three systems from M0. "Supported" means that someone has also run a windowed build there. Compiling is not enough.

### The web

The web is not a target. The renderer depends on texture binding arrays, which `wgpu` marks as native only. Browsers offer no raw QUIC or UDP sockets, so the transport would need a WebTransport version. Memory limits and threading rules in browsers also work against large streamed worlds. WebGPU support is wide on Windows and macOS, but on Linux it still depends on the browser and GPU.

Supporting it would mean a second, reduced renderer. The question can be reopened after M8 if a project needs it. A small companion page, such as a map or account view, does not need the engine at all.

## Testing

- **Unit tests** for rules, coordinates, codecs and graph ordering, without a GPU.
- **Headless application tests** that run ticks and inspect the world.
- **Image tests** that render offscreen and compare with approved pictures, with a tolerance per GPU family.
- **Network tests** with simulated delay, loss, reordering and reconnection.
- **Crash tests** that stop a server at random points and check that nothing was lost or duplicated.
- **Long runs** that watch memory, tick time and storage growth.
- **Layering tests** for the crate table and for a server build free of GPU, window and audio crates.

Before a commit: `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test` must pass. Unsafe code is denied across the workspace; a module that needs it opts in and explains each block.

## Roadmap

Each milestone ends with something that runs, and is done when its proof holds. The riskiest parts, large coordinates and networking, come before visual polish.

| | Milestone | Contents | Done when |
|---|---|---|---|
| **M0** | Foundations | Workspace, CI on three systems, core, ECS, `App` and `Gem`, headless runner, layering tests, `ae new` | A headless app runs with one gem from this repository and one from outside it, and leaving a gem out leaves no trace in the binary |
| **M1** | First light | Window, input, render graph, GPU scene, glTF, materials, sun, GPU culling, hot-patching trial | 100,000 instances of a few meshes are culled and drawn by the GPU on all three systems |
| **M2** | Large world | Sector coordinates, streaming, terrain gem, Astra Terrain import, strategic camera, picking | `flight` passes, and a scene looks identical at the origin and a million kilometres away |
| **M3** | Online | Net and replication gems, commands, areas of interest, rules per component, presets, prediction, regions, channels and rooms as separate worlds, load-test clients | Two players and 500 simulated clients share a world on a Linux server with 100 ms delay and 2% loss |
| **M4** | Outdoors | Shadows, atmosphere, water, ambient occlusion, anti-aliasing, post-processing | `open-water` meets its target on the M1 Pro |
| **M5** | Density | Vegetation, impostors, animation and crowds, navigation, roads | `overland` meets its target, and the shading choice is confirmed or changed |
| **M6** | Persistence | Persistence and worldgen gems, simulation tiers, scheduled events, migrations | A world grows by 1,000 sectors while running, the server is killed at random, and nothing is lost |
| **M7** | Complete game layer | UI, audio, vfx, overlays, settings, input mapping | A sample project has menus, sound, effects and a playable loop, using public API only |
| **M8** | Editor | Editor library, scene editing, properties, placement, play in editor | Someone who did not write it builds the sample scene from nothing |
| **M9** | Cluster | Regions over many processes, transfer, balancing, rolling restart | Regions move between machines during a load test with no lost or duplicated entity |
| **M10** | First release | Packaging, signing, crash reports, guides, stable gem contract | A project outside this repository ships builds for all three systems |

A game can start on the engine after **M3**, and its needs should then set priorities within the later milestones. The editor was meant to come late; its first version was asked for in December 2026 and exists. Placing on land, a profiler view and panels from gems are still M8.

The sample project in M7 is a small neutral demonstration. It is not a real game and shares no code with one.

## Risks

| Risk | Answer |
|---|---|
| The scope is very large for a small team | Milestones that each run; gems that can wait; existing crates wherever they are good enough |
| An engine built with no game shapes itself around guesses | A real project starts after M3, and its needs enter as generic requirements |
| `bevy_ecs` changes break gameplay code | Pinned version, one re-exporting crate, upgrades between milestones |
| `wgpu` lacks a feature on one system | The table above is checked again on every upgrade; the design avoids experimental features |
| Rust compile times slow gameplay work | Data reload, hot patching, small crates; rebuild time is a tracked benchmark |
| Moving regions between machines comes too late to fix | Regions are separate worlds with messages from M3 |
| Astra and the engine drift apart on `wgpu` | Joint upgrades, and a CI build of the editor against Astra's main branch |
| Windows and Linux are found broken late | CI from M0, and windowed checks on real machines in every milestone from M1 |

## Decision log

"Required" entries come from the project brief. "Proposed" entries were chosen while writing this document and wait for confirmation. "Confirmed" entries were proposals that have been accepted.

| Date | Status | Decision | Why |
|---|---|---|---|
| 2026-12-22 | Required | Separate repository from any game | The engine has to serve more than one project |
| 2026-12-22 | Required | Gameplay is written in Rust | One language from engine to rules |
| 2026-12-22 | Required | Windows, macOS and Linux | The target is PC |
| 2026-12-22 | Required | Optional features are gems, and others can write them | Light games, and growth outside this repository |
| 2026-12-22 | Proposed | Gems are statically linked Cargo crates | Rust has no stable binary interface; Cargo already resolves versions; unused gems cost nothing |
| 2026-12-22 | Proposed | Client, shared and editor parts are separate crates, not features | Cargo merges features, which could bring the renderer into a server |
| 2026-12-22 | Confirmed | Use `bevy_ecs`, not our own ECS and not all of Bevy | Mature and usable alone; the renderer, world and network model are where this engine differs |
| 2026-12-22 | Confirmed | Fully open source, under MIT or Apache-2.0 | The same terms as Astra; anyone can use the engine and write gems for it |
| 2026-12-22 | Proposed | `wgpu` for graphics | One API over three systems, and already used by Astra |
| 2026-12-22 | Proposed | Clustered forward shading | One path for all surfaces; suits tile-based GPUs; reviewed in M5 |
| 2026-12-22 | Proposed | Authoritative server with replicated state, not lockstep | Persistent worlds, late joining, hidden information |
| 2026-12-22 | Proposed | QUIC transport | Encryption, streams and datagrams in one maintained library |
| 2026-12-22 | Proposed | Integer sectors with `f32` offsets, not `f64` positions | Constant precision, compact on the GPU and the network, matches streaming |
| 2026-12-22 | Proposed | Generated land is stored, not regenerated on clients | Platforms can differ, and old land must not change |
| 2026-12-22 | Proposed | The editor is a library built with Astra | It knows the project's types, and it proves Astra |
| 2026-12-22 | Proposed | No web target | A second renderer and transport would be needed |
| 2026-12-22 | Required | The editor uses `astra-gui` by git from its main branch, as Astra Terrain does | One GUI for all Astra projects; `Cargo.lock` keeps builds repeatable |
| 2026-12-22 | Proposed | Schedules run systems in turn; parallelism comes from regions side by side and `par_iter` | For small worlds threads cost more than they save, and they allocate every tick. Figures in `docs/architecture.md`. A single world of 10,000 entities or more pays for it, so this is reviewed with the first real workload |
| 2026-12-22 | Proposed | One `App` per region, built from the same gems | Gems keep ordinary access to their world, and nothing has to change in them for M3 |
| 2026-12-22 | Proposed | Time per gem by wrapping its systems with Bevy's `AdapterSystem` | No unsafe code and nothing for the author to do; 0.2 µs per tick for eight systems, nothing when off |
| 2026-12-22 | Proposed | A small window in `ae-editor` from M0, editing still in M8 | Finds out early if the engine and Astra stop fitting together |
| 2026-12-22 | Proposed | Two facades: `astra-engine`, and `astra-engine-client` with window and renderer | The same reason as for the sides of a gem: a feature would be merged into the server |
| 2026-12-22 | Proposed | The GPU appends visible instances to one range per mesh primitive, with an atomic counter | One draw per primitive on every system. A draw per instance would cost the CPU time for each, and a prefix sum needs more passes. Memory grows with instances × primitives × views, which is the reason to review it in M4 |
| 2026-12-22 | Proposed | M1 culls by view only, not by what hides what | No dense scene to measure yet; the layout leaves room for it |
| 2026-12-22 | Proposed | All textures in one table of 1,024, and devices without such tables are refused | Draws with different textures stay one draw call list. Vulkan, Direct3D 12 and Metal have them on desktop hardware |
| 2026-12-22 | Proposed | Gems share WGSL as Rust constants that are joined | Cargo handles versions and missing parts. `naga_oil` has real imports, but its newest version needs naga 30 while wgpu 31 is in use, so it would delay every upgrade |
| 2026-12-22 | Proposed | Direct3D 12 first on Windows, Vulkan if it fails | The system's own API. wgpu would choose Vulkan first |
| 2026-12-22 | Proposed | Hot patching with `subsecond`, as a feature that is off by default | Works in the trial for all crates of a game, needs no change to systems, and leaves ordinary builds untouched |
| 2026-12-22 | Proposed | Our own replication, not `bevy_replicon` | That needs the `bevy` crate and with it `bevy_app`, selects its side by Cargo features, and has no budget of bytes per client |
| 2026-12-22 | Accepted | The network fits strategy games, MMORPGs and shooters through building blocks. Presets only set values, and the engine never asks for the type of a game | Asked for by the owner. Many games are mixtures |
| 2026-12-22 | Proposed | One object owns all connections and hands them to worlds, each with a `ServerLink` of its own | Advised by a brainstorm with EGM. Worlds stay unaware of each other, and there is one place that knows where a player is |
| 2026-12-22 | Proposed | What travels with a player are named components of the `Player` entity, packed and removed in one step. The world changes at once, and the client confirms afterwards | One owner at every moment. The brainstorm advised to ask the client first; then a client that does not answer would hold up the server. The price is that commands under way are ignored |
| 2026-12-22 | Proposed | Worlds are passed to a fixed number of threads as values, the one that is due first goes first | As advised by the brainstorm, and now measured: 200 rooms keep their time next to a very slow one. One thread per world would need hundreds of them |
| 2026-12-22 | Proposed | A world that panics is thrown away whole, and its players are disconnected | Bevy loses the schedule that panicked, and the rest can be half changed. Saving players out of it could copy or damage items |
| 2026-12-22 | Proposed | Channels and rooms first. A border that nobody notices comes after them, as a step of its own | It needs mirrored entities, names that are unique across regions and ticks in step, and none of that is measured |
| 2026-12-22 | Proposed | Regions publish complete pictures of what is near a border in every tick, and not only changes | Differs from the brainstorm. Within a process copying is cheap, and nothing can get out of step. Between machines (M9) changes will be needed. Four regions cost 10 to 17% more than one world, and the largest takes less than a third |
| 2026-12-22 | Accepted | Rooms (a match, a dungeon) and channels (copies of a place) are part of M3, on the same code as regions. A lobby and simple matchmaking become optional gems after M3 | They are all worlds that run by themselves on a server. Accounts, payments and chat stay outside |
| 2026-12-22 | Accepted | Rules per component, presets and prediction are part of M3, before regions. Rewinding the server to check hits comes later, as a gem | MMORPGs and shooters move a character directly, and an order that takes a round trip feels broken there |
| 2026-12-22 | Proposed | At a border, regions exchange encoded records of what is near it. When a player crosses, all that the server knows about the client goes along, and the client is told nothing | From a brainstorm with four alternatives. Mirrored entities would be found by rules, and a client with two regions at once needs twice the traffic. A test showed first that a client does not notice |
| 2026-12-22 | Proposed | Each region counts its own ticks. The count that a client sees follows the real time over a border | The brainstorm proposed "the last tick plus one". Tried out, that gave a client one tick too many on each way there and back, which also makes it faster than others |
| 2026-12-22 | Proposed | Prediction repeats all inputs from each state of the server, and movement is a function that can only read the world | A brainstorm with EGM advised this, but with a schedule of systems for the movement. The function was chosen because the compiler then rules out side effects of repeating |
| 2026-12-22 | Proposed | Inputs name the tick that they are for, and the server takes one step per tick | Nobody gets faster by sending more, and the state for a tick fits the input for it |
| 2026-12-22 | Proposed | Players see by distance and by 64 groups per world, not by a function of the game | It is asked half a million times per tick, so it has to be data. Fog of war sets the groups of an entity |
| 2026-12-22 | Proposed | QUIC with `ring`, on threads of its own; ticks only use queues | A tick must not wait for a lock that sending holds. `ring` needs no other tools than a C compiler |
| 2026-12-22 | Proposed | Cubic by default, BBR as a setting | Measured with 500 connections at 32 KB/s and 2% loss. At a round trip of 100 ms the slowest 1% of datagrams take 95 ms with Cubic and 67 ms with BBR; at 200 ms it is 428 ms and 117 ms. quinn calls its BBR experimental |
| 2026-12-22 | Proposed | `Steady` by default instead: CUBIC that never has less than 32 KB under way, unless nothing at all arrives | With 2% loss and 100 ms each way, CUBIC held back the inputs of players: silences of 200 ms in the median and corrections of up to 1.79 m at 60 ticks per second. With the floor it is 33 ms and none, as with BBR, which quinn calls experimental. A game has a budget of its own, so it does not need to be slowed down below that |
| 2026-12-22 | Proposed | Health and metrics are a gem, off until a server asks for it, and one world that hangs does not make the server unhealthy | The page has no password. Starting the server again because of one room would throw everyone else out |
| 2026-12-22 | Proposed | M4 is built in this order: light in a wide range, GPU times, sky and haze, water, shadows, then anti-aliasing and ambient occlusion | An EGM brainstorm recommended nearly the same. Each step gives something to look at and to measure before the next one depends on it |
| 2026-12-22 | Proposed | Haze is one pass over the finished picture that reads the depth, and not a part of every shader | The brainstorm recommended data that all shaders share. With a pass, terrain, units and later trees need nothing for it. Water, which one can see through, will have to add its own haze |
| 2026-12-23 | Proposed | Clouds are a gem of their own, and shade of floating things is a map in the renderer | A game without clouds pays nothing for them. Anything that floats can fill the map, and surfaces do not need to know what it is |
| 2026-12-23 | Proposed | Clouds cost 1.0 to 1.9 ms at 1440p on an M4, and 1.2 ms in low quality | The goal of 1.5 ms is met at 720p except in storms, and at 1440p with single clouds. Sum of their passes; see [docs/architecture.md](docs/architecture.md#clouds). To be measured again on the M1 Pro and real PCs |
| 2026-12-23 | Proposed | Bounced light is our own gem, with ordinary compute shaders only. Ray tracing hardware is never needed | It must look the same on every brand of GPU. It is made from public talks and papers, never from Unreal's source. Patents were not checked |
| 2026-12-23 | Proposed | Near the camera, the world is kept as columns of up to three solid slabs, with probes that stand on floors. Open land keeps its constant sky light | Compared on the CPU with exact light, 400 paths per pixel, as the mean error of the shown colour (constant, then slabs and probes): street 0.117 and 0.038, room 0.472 and 0.057, cave 0.527 and 0.071. The exact pictures have grain of 0.011, 0.038 and 0.024. On open land the constant is off by 0.003. The limit was 0.03, so indoors is much better but has not passed. One view of each scene; nothing ran on a GPU yet |
| 2026-12-23 | Proposed | No stored skyline for each compass direction, which was the brainstorm's main idea | In the same test it was not clearly better than one number for the visible sky: 0.006 and 0.004 on land, 0.069 and 0.056 in the street |
| 2026-12-23 | Proposed | Probes march in steps of half a metre up to 8 m, and keep one direction of light for each of red, green and blue | Twelve steps that grow jumped over walls and let in 3 times too much light. One direction for all colours made land green from below: 0.015, and 0.006 with three |
| 2026-12-23 | Proposed | A pixel may read at most three textures for bounced light | Measured on an M4 at 1440p, twelve rounds: six more reads cost 0.85 ms and twelve 1.67 ms, which is 26 million reads per ms. Not measured on an M1 Pro |
| 2026-12-23 | Proposed | The shape of the sea is one list of at most 96 waves, the same on server and GPU. Not the usual three or four pictures of waves from an FFT | An EGM brainstorm preferred it by three lenses to one. Pictures made offline with 96 and with about 2,000 waves looked nearly alike at 10 and 22 m/s. 200 ships take 0.55 ms per tick on an M4 |
| 2026-12-23 | Proposed | Waves below 8 m are only slopes for the light, in one picture of 32 m. What is smaller than a pixel becomes roughness | Calculated from the spectrum at 10 m/s: they have 0.6% of the energy of the height and 72% of the slopes. Nothing depends on earlier frames, so shading should not flicker. Built with one Fourier transform of 256 × 256, for slopes only |
| 2026-12-23 | Proposed | Water is drawn after the land and before the sky, and writes depth | Haze and clouds then cover it without code of its own, unlike what was planned for see-through water |
| 2026-12-23 | Proposed | Pixels do not add up waves. Slopes of waves from 8 to 64 m are in one picture that repeats in every sector, and those of longer ones come from the points of the grid | Tried first with up to 96 waves per pixel: 11 to 18 ms at 1440p on an M4. Now the whole sea costs 1.4 to 1.9 ms and looks the same. The picture holds slopes and no heights |
| 2026-12-23 | Proposed | Foam is a formula of the moment, with limits from a bell curve, and no picture of old foam is kept | The push of many waves follows a bell curve, so the limit for the measured part of white sea is known for every wind. A test counts it at 10, 15 and 22 m/s. All players see the same, and nothing from earlier frames can flicker. Foam costs about 0.5 ms at 1440p on an M4 |
| 2026-12-23 | Open | Two US patents about water: 8,232,999 (three layers of ever shorter waves that give a height) and 8,878,856 (claim 23: a height field with shorter waves added) | Heights come from one list, so there are no layers of heights; pictures only hold slopes. Claim 23 is so wide that it is not clearly outside. Someone who knows patent law has to look at both before a commercial release |
| 2026-12-23 | Proposed | Anti-aliasing is a filter of our own after tone mapping, guided by depth. No MSAA and nothing temporal | Measured on an M4 at 1440p: the filter costs 0.2 to 0.5 ms for land and sea, MSAA with 4 samples 0.7 to 2.5 ms. MSAA is much better for fields of tiny boxes (worst tile 32 instead of 60) but hardly helps the sea, whose errors are in its shading. Temporal methods were left out because of ghosting |
| 2026-12-23 | Proposed | Reflected clouds are a sky picture from a mirrored eye, not rays per pixel of water | The cost does not depend on the screen, and it is right from any height. Pictures are frozen moments that are moved and blended, without jitter, so there is no flicker and there are no ghosts |
| 2026-12-23 | Proposed | Far clouds lose light per colour, not by the average of the haze | Otherwise they look green or lilac |
| 2026-12-23 | Proposed | Lamps are assigned on the CPU, as bits for 48 × 27 parts of the picture and for 128 slabs of distance | Compared on an M4 at 1440p with 256 lamps, seen from a hill (assignment + picture): lists on the CPU 0.29 + 1.19 ms, a grid made by the GPU 0.07 + 1.72 ms, z-bins 0.24 + 1.43 ms, this 0.09 + 1.22 ms. Lists send twelve times as much per frame. To be measured on desktop GPUs |
| 2026-12-23 | Proposed | At most 512 lamps in a picture, and no limit for a place | A limit for each place would show where parts of the picture end. The least important ones fade. Between lamps that matter alike a fixed luck decides: without it a city of 4,000 equal lamps had 0.03% of its light, with it 64% |
| 2026-12-23 | Proposed | Light of lamps that is smaller than a pixel is spread to its size, cones too | It flickered without. Against pictures with 16 times as many pixels, the worst square now changes by less than 1 of 255 too much. It needs no earlier frames |
| 2026-12-23 | Proposed | Lamps are always bind group 3, and each pass has a second pipeline without them | No measurable cost without lamps, and shadows can be added without changing those who use it |
| 2026-12-23 | Proposed | The strength of lamps is in the unit of the sun, at 1 m, and not in lumens | Nights in games are much brighter than real ones, so real numbers would look wrong |
| 2026-12-23 | Proposed | The depth that waves feel is stored apart from the real one, and changes by at most 0.35 m per metre | Waves do not fold. It costs waves next to cliffs |
| 2026-12-23 | Proposed | The bed of the sea has points 8 m apart | 133 kB per sector in memory. With 4 m it would be four times as much |
| 2026-12-23 | Proposed | Where a river meets other water, that water rules | There is no step between them, and no second formula |
| 2026-12-23 | Proposed | Short ripples get the energy that Cox and Munk measured, and sharp crests | The user saw oil and not water: half of the real steepness was only blur |
| 2026-12-23 | Proposed | Shafts under water are a table of exact sums along lines, not steps per pixel | Steps gave smears and bands, and hiding them needs noise that changes |
| 2026-12-23 | Proposed | The eye gets used to the depth in the water's own shader, not through `Look::exposure` | A picture that is half under water stays right |
| 2026-12-23 | Proposed | The water gem draws ripples in the sand, only on the `Bed` | Terrain has no textures for it yet |
| 2026-12-23 | Proposed | No particles from breaking crests | US 8,878,856. Foam from below is part of the surface |
| 2026-12-23 | Proposed | Floating uses an implicit step | Explicit forces threw light things into the air at 20 ticks per second |
| 2026-12-23 | Proposed | Lakes and rivers are triangles that stay in their places, drawn by the shader of the sea | They follow their banks exactly and do not jump. One shader keeps them alike. Only rivers blend with what is behind, as blending costs up to 1 ms on an M4 |
| 2026-12-22 | Proposed | The CPU chooses which pieces of terrain are drawn, unlike for meshes | There are only a few hundred, and the same walk decides what to load |
| 2026-12-22 | Proposed | Two threads of the terrain gem read its files | There is no asset crate yet. They move to its pool when there is one |
| 2026-12-22 | Proposed | Offsets count from the middle of a sector, not from a corner | Half the largest number, so twice the precision, and a small scene around the origin stays in one sector |
| 2026-12-22 | Proposed | `glam` 0.33 and not the newest | The version that Bevy's reflection uses, so there will be one set of vector types |
| 2026-12-22 | Proposed | `tracing` and `tracing-subscriber` for logs, `bevy_tasks` for the thread pool, `serde_json`, `tempfile` and `stats_alloc` in tests | Structured logs are part of the headless runner; Bevy's `par_iter` needs its own pool |
| 2026-12-23 | Proposed | Surf is a row of numbered waves, each a formula of place and moment, and not a simulation | Servers and players agree without sending anything, and nothing is stored. The price is that waves do not react to each other or to things in the water |
| 2026-12-23 | Proposed | Bed files have a new version: the time to the shore goes on over land | Waves need it to run up the beach as one. Old `.bed` files are refused and have to be cooked again |
| 2026-12-23 | Open | Water costs 6.7 ms on the beach and 3.5 ms on the open sea on an M4 at 1440p. The goals were 1.5 ms for the sea and 0.4 ms more for surf | Pipelines without the code for surf saved 1.0 to 1.3 ms. What is left is mostly foam and the look through the water. Looking for the highest water makes questions in the surf 6 times as expensive as elsewhere |
| 2026-12-23 | Required | The optional `vfx` gem replaces `particles`. Astra VFX stays a standalone tool. | Both use one .avfx file and one simulation in the core crates of the tool. See the [design study](docs/vfx.md). Only the client needs graphics. |
| 2026-12-23 | Proposed | Pin the client to Astra VFX Git revision `126422e` for `vfx-model`, `vfx-plan`, `vfx-gpu` and `vfx-spark`. | Reuse document validation, planning, GPU records and simulation. Keep the server free of all four. Use `serde_json` for graph count limits before link resolution and `bytemuck` for the checked GPU uniform layout. |
| 2026-12-23 | Proposed | Keep shared pages, batched motion and bolt work in Astra VFX. The client handles priority, sector offsets and scene drawing. | The tool and the game share one simulation. A 64-point page fits one workgroup. The [study](docs/vfx.md) records the capacity comparison, M4 results and remaining checks. |
| 2026-12-23 | Proposed | Use the atmosphere client for its public haze shader and tables when the game adds AtmosphereGem. | Reuse the same air as the scene. The renderer supplies SunShade for cloud height and shadow and LocalLights for scene lamps. The cloud and water clients are test dependencies for pictures of the complete scene. Neither the server nor the effect tool needs a new dependency. |
| 2026-12-23 | Proposed | Let the solver report safe bounds and restore fixed emitters from their last live interval. Keep camera policy and drawing limits in the client. | Hidden requests retain their start time without keeping GPU pages. Priority and projected size can reduce drawing without changing particle motion. |
| 2026-12-23 | Proposed | Use the shared terrain gem in the VFX client to import a fixed square of level zero height pages before playback. | Page layout, scale and coordinates come from the terrain API. The solver only receives a relative grid. No terrain renderer or per-particle CPU queries. |
| 2026-12-23 | Proposed | Store typed overrides and an optional entity socket per playback handle. | The identity check prevents changes to the wrong occupant. Colour, brightness and width change drawing. Birth transforms, terrain contact and lightning targets belong in the shared solver. |
| 2026-12-23 | Confirmed | Keep the shared ocean. Match shore contact to the ground triangles, animate breaking sections and carry foam with the local wash. | The [shore study](docs/shoreline.md) measured a median 31 cm offset on the example beach. The fitted static contour matched the terrain within 2 mm. The geometry benchmark found no folded edges on the sampled shallow beach after spreading the broken front and keeping the impact foam on the surface. Reserve a live shallow-water patch for changing obstacles or currents. |
| 2026-12-24 | Proposed | Around the camera, surf is a simulation of shallow water that the formula feeds. It is only for the eye | Waves have to act on each other to run up, drain and collide, and the user saw that they did not. Servers keep the formula, so nothing is sent. Around boats the formula leads the simulation, so that they fit into the water |
| 2026-12-24 | Proposed | The simulation of the surf has a small square with cells of 25 cm inside of a wide one with cells of 1 m | The user saw the border of the small one ahead of a moving camera, as if the water was loaded again. Now it only gets finer. The wide square costs 0.3 ms |
| 2026-12-24 | Proposed | Spray only where water hits water that runs back, or a wall | Breaking crests throw none because of US 8,878,856 |
| 2026-12-23 | Proposed | Use stats_alloc in VFX tests and the client allocation benchmark only. | Count shared slot changes and whole frames separately. Keep the counter out of the game and out of timing runs. |
| 2026-12-23 | Proposed | Use optional shared net and replication gems and serde for a fixed effect record. | Reuse interest, reliable lifetime and the server clock. Only the game may start a record. Keep files, motion and rendering off the server. |
| 2026-12-23 | Required | The editor starts before M8. It looks exactly like Astra VFX and is arranged like Unity | The user asked for it. One look for all Astra tools; Unity's arrangement is simpler than Unreal's |
| 2026-12-23 | Proposed | Scenes are JSON files in a crate of their own, `ae-scene`, with `serde` and `serde_json` | Games read them without the editor. Text can be compared and merged |
| 2026-12-23 | Proposed | Parts describe their own properties, instead of Bevy's reflection | The editor needs names, units and limits, which types do not have. A gem writes one table |
| 2026-12-23 | Proposed | Play runs a second world, on the GPU device of the window | A game can never damage the scene that is edited. `png` in the editor is for pictures without a window |
| 2026-12-24 | Required | Scripts like in Unity, before physics | The user asked for it. Physics needs a place where a game reacts to collisions |
| 2026-12-24 | Proposed | Scripts are Rust in a crate of their own, `ae-script`, and no other language | Building the example again takes about a second. One language, full speed, and no second way to reach the engine |
| 2026-12-24 | Proposed | New scripts start the program again beside the old one instead of loading a library | No unsafe code, fields can change, and code that crashes at its start takes nothing away |
| 2026-12-24 | Required | No editor for code inside of the engine. Scripts open in a program that the person chooses | The user decided it: people have their own editor, and agents write much of the code |
| 2026-12-24 | Required | Thousands of monsters around a player without lag, as with Unity's DOTS | The user asked for it. Every system is measured with thousands of things that move, not only with ones that rest |
| 2026-12-24 | Proposed | `rapier3d` 0.36 with `simd8` and `parallel`, only inside of `ae-gem-physics` | 10,000 bodies in a crowd take 4.6 ms instead of 10.9 ms. The server decides, so equal results on all machines are not needed |
| 2026-12-24 | Proposed | New shapes get a collider by themselves, and a body brings one along | It is so in Unity, and nothing falls through a floor by surprise |
| 2026-12-24 | Proposed | Characters are our own code, and posts to each other | 5,000 in one crowd take 4.6 ms, about a quarter of what casts against each other took, and nobody ends up on the head of another |
| 2026-12-24 | Required | Documentation in Markdown, with a page for every type. A site made with Nuxt comes later | The user asked for it. It is made from the comments in the code by `ae docs`, so nobody writes names and parameters twice. `serde_json` in `ae-cli` reads what rustdoc writes |
| 2026-12-24 | Proposed | Settings in scenes can point to other objects by their number, as `Value::Object` | A joint needs it, and scripts have it as `Target`. Copies point to each other, and what is removed is forgotten |
| 2026-12-24 | Proposed | Land is solid only around bodies, as an optional feature of the terrain gem | Servers have it without drawing. Finding the land below 10,000 bodies takes 0.35 ms |
| 2026-12-24 | Proposed | Scripts have timers and messages in place of coroutines and direct calls | No async runtime and no unsafe code, and thousands that wait cost nothing |
| 2026-12-24 | Required | Scripts hear all that Unity's scripts hear, where the engine has it | The user asked for it. Left out are two dimensions, drawing by single objects and sound samples, which gems do. The manual has a table |
| 2026-12-24 | Proposed | The interface of a game is made of objects with parts, and not of Astra's widgets | It is built in the editor like everything else, and thousands of names over things are possible. Astra draws and sets the text: `Renderer::render_over` in `astra-render` keeps the picture below |
| 2026-12-24 | Proposed | `kira` 0.12 mixes sounds, inside of the `audio` gem only. Which voices are heard, from where and how loud is our own code | Thousands of things make sounds, and a mixer has room for some dozens. Its decoder `symphonia` is under MPL-2.0: games may use it freely, and only changes of its own files have to be published. Linux needs `libasound2-dev` to build |
| 2026-12-24 | Proposed | `image` 0.25 with PNG and JPEG reads pictures for the interface | It was in the build already, for models |
| 2026-12-24 | Proposed | `arboard` 3.7 for copying and pasting in text fields of a game, inside of the `ui` gem | Astra has the same one, so the editor does not get larger |
| 2026-12-24 | Proposed | Scripts keep values in one JSON file with a version, replaced as a whole | A crash leaves the old file or the new one. A file that cannot be read is put aside and never overwritten |
| 2026-12-24 | Required | Animation is to rival that of Unreal, and effects are to rival Niagara. Both are built in stages | The user asked for it. See the [plan for animation](docs/animation.md); effects are in Astra VFX |
| 2026-12-24 | Proposed | Heroes are animated on the CPU with graphs, crowds on the GPU, and both fill the same buffer of bones | Rules on a server need poses and events without a GPU, and thousands of monsters need neither graphs nor work for the CPU |
| 2026-12-24 | Proposed | A movement goes over to the next one from the pose that was shown last, and not by mixing two movements | It can be interrupted at any time without a jump, and costs one movement and not two. The pose stays on the GPU |
| 2026-12-24 | Proposed | `gltf` is also used by `ae-gem-animation` | Servers need skeletons and movements, and the renderer, which has it already, is not on a server. Without pictures it brings little along |
| 2026-12-24 | Proposed | Meshes get versions with fewer triangles when they are loaded, with code of our own | Real models have ten times the triangles of the test figure, and 5,000 of them took 27.8 ms to draw. Now they take 3.0 ms (`cargo bench -p ae-gem-animation-client`, M4) and look the same. Quadric errors are old and free, and pulling corners to corners keeps bones and textures |
| 2026-12-24 | Required | Animation is tried with ready-made models and movements, not with home-made ones | The user asked for it. The Universal Animation Library by Quaternius is CC0 and has a mannequin with 46 movements |
| 2026-12-24 | Required | Materials get a graph of nodes, like those of Unreal's materials and Unity's Shader Graph | The user asked for it. It is planned after the first stages of animation. It is to use `astra-nodegraph`, as Astra VFX does, and to become one WGSL shader per kind of material. It is called the material graph. It has no fixed list of effects: whatever a surface can look like should be possible to build from nodes, as in Unreal, and new nodes can be added. Texture bombing, parallax, a glowing or holographic sword and brushes that paint the ground were only examples of the user. It works together with Astra VFX, such as for flames that leave a sword. It is not a visual language for game rules; those stay in Rust scripts |
| 2026-12-24 | Proposed | Graphs of animation are JSON files that end in `.agraph`, with `serde` and `serde_json` in `ae-gem-animation` | They can be read, compared and written by people, tools and the editor to come. Both crates are used in the workspace already |
| 2026-12-24 | Proposed | The CPU works out heroes only in ticks and only if they may be seen, and the GPU mixes the last two poses | It costs the same at 60 and at 240 frames a second, and rules see the same pose as the server |
| 2026-12-24 | Required | A model with LODs of its own keeps them. The engine makes some only if there are none, or if the shape asks for it | The user asked for it. Until now all versions in a file were drawn on top of each other |
| 2026-12-24 | Required | Geometry as fine as in films, without LODs that are seen to change: a rival to Nanite that is our own invention | The user asked for it. Open worlds are to be a strong point of the engine, with trees of 200,000 triangles, and LODs fail there. Not a copy of the system of Epic: papers and patents are read first |
| 2026-12-24 | Proposed | Corners slide to their parents by a pure function of the camera, and cells of original triangles need no locked rims | No gaps in 144 cases with scanned models, no jumps, and one or two steps for each corner. Leaves need steps of their own. See the [plan for geometry](docs/geometry.md) |
| 2026-12-24 | Required | Geometry without levels is called Regolith, in the editor and in the code | The user chose the name |
| 2026-12-24 | Proposed | Regolith meshes are a choice of the shape, and not what Automatic does | Stage 1 is for solid things. Leaves vanish too early and models with bones are not supported, and 10,000 rocks cost 5.0 ms and not 10.4 ms, but one alone costs a little more (`cargo bench -p ae-render --bench regolith`, M4) |
| 2026-12-24 | Proposed | What is made ready from a model is kept in `.astra/meshes` of the project | A rock of 109,114 triangles takes about 0.7 s. The file has a sum of what it was made from, so it is never out of date |
| 2026-12-24 | Proposed | Objects can have a file of their own, and scenes hold links to it with what is different. Links are filled in when a scene is shown | A change reaches every copy, and nothing else in the engine has to know about links. Changing single settings deep inside of one copy is left out: it is unlinked, or gets a file of its own |
| 2026-12-24 | Proposed | Controls have names in one file of the project, and players change them while they play | Scripts work with every device without knowing it. Part of `ae-script`, as nothing else needs it yet |
| 2026-12-24 | Proposed | Settings can be lists and groups, in each other as well. A copy of an object that changes one item has the whole list for its own | Merging lists item by item has no clear meaning once one was removed or moved |
| 2026-12-24 | Proposed | Ways are found on cells that are measured with the questions of physics, and all who go to one goal share a search from the goal | Nothing has to be prepared or stored, doors can open, and it is always what characters collide with. 10,000 walkers take 2.3 to 2.6 ms in a tick on an M4 |
| 2026-12-24 | Proposed | Crowds are one more function of ordinary scripts and no other kind of script. Each sees the world before the tick and changes only itself | Nothing new to learn or to register, and the compiler keeps the rules. 10,000 are 3.7 times as fast on an M4 with ten cores |
| 2026-12-24 | Proposed | Scenes and scripts run on a server. `ae-input` and `ae-look` hold as data what they share with window and renderer, and `ae-scene-client` has the meshes | The same script is the rule on the server and the behaviour in a game for one player. The facades stay two crates, so nothing of the GPU can get in |
| 2026-12-24 | Proposed | Keys and buttons have names of our own, and no longer those of `winit` and `gilrs` | A server cannot have those crates, and a new version of them is no longer a change of our interface |
| 2026-12-24 | Proposed | Physics and navigation are one gem each, for both sides. Their client crates are gone | They had nothing that needs a GPU. One gem is easier to choose than two |
| 2026-12-24 | Proposed | `gltf` in `ae-gem-physics` | A server needs the triangles of models that others collide with. The renderer and the animation gem use it already |
| 2026-12-24 | Proposed | `ae-gem-animation` depends on `ae-gem-physics` | Feet have to find the ground and bodies have to fall, on servers too. Navigation depends on it in the same way. Without the gem in the app, characters move as before |
| 2026-12-24 | Proposed | The part for animation and its functions for scripts are in the shared crate | Scenes and scripts run on servers now, and a server decides whom a sword hits and who falls |
| 2026-12-24 | Proposed | Gems add panels to the editor, from crates that end in `-editor`. These may depend on `ae-editor`, and the layering test allows only them | It was planned from the beginning. The editor does not have to know any gem, and a gem from outside can do the same |
| 2026-12-24 | Proposed | Graphs of animation are drawn as cards and arrows on `astra-canvas`, and not with `astra-nodegraph` | States go back and forth. With a port for each way the wires ran behind the cards and could not be read. The graph of materials is one for `astra-nodegraph` |
| 2026-12-24 | Proposed | Movements are carried over to other bodies when a model is read, and not while the game runs | It costs nothing in a frame, and the crowd on the GPU has it too. The names of joints say what is what, so nobody has to set up a skeleton as in Unreal |
| 2026-12-24 | Proposed | Movements are packed with our own simple form: 16 bits for a number, what stands still once, and fewer samples for slow ones. CPU and GPU read it without unpacking | 5.5 times smaller, and no slower. Better packing is known, but it needs a decoder with a state, or several reads for one joint |
| 2026-12-24 | Proposed | Who is small in the picture has fewer joints and fewer poses in a second | The bones of 5,000 take 0.13 ms on the GPU and not 0.66 ms (`cargo bench -p ae-gem-animation-client`, M4) |
| 2026-12-24 | Required | A script can rest and keep what it knows. Its updates wait, and touches, messages and timers still reach it | The user asked for it. `turn_off` still removes a script, as it does with every other part. Unity does the same with what reaches a disabled script |
| 2026-12-24 | Required | `on_sketch` also draws in a scene that is edited, and gets `&self` and `&Me` | The user asked for it. No script has started there, and it must not change what is edited, so the compiler forbids it |
| 2026-12-24 | Required | `on_edit` lets a script correct its settings and those of its own object while a scene is edited. It gets `Edited` and not `Me` | The user asked for it. The result is in the scene and in the same step of the history, so the file, the inspector and the picture always agree. With `Me` a script could change what no file knows |
| 2026-12-24 | Proposed | Motion matching is the plain one of 2016: one search for the whole body, by distances | Electronic Arts has patents on a search for each limb by its phase, and on networks that learn poses. The plain method is public and older. See [how a movement chooses itself](docs/animation.md#how-a-movement-chooses-itself) |
| 2026-12-24 | Proposed | The example project has recorded walks of the 100STYLE dataset, which is CC BY 4.0 | Choosing needs recordings with starts and turns, and no CC0 ones were found that fit. The licence asks for the names of the authors, which are in `models/README.md` |
| 2026-12-24 | Proposed | Each corner has a list of only those shapes that move it | A head has 57 shapes, and most corners are moved by few. 40 large faces that change take 0.55 ms more on the GPU, and 5,000 that are too small to blend take 0.2 ms in a tick (`cargo bench -p ae-gem-animation-client --bench faces`, M4) |
| 2026-12-24 | Proposed | Movements of the editor are `.aclip` files with keys that differ from another movement, and become ordinary movements when they are read | They are small, can be compared, and change a recording without copying it. Nothing else has to know them |
| 2026-12-24 | Proposed | The editor has a timeline and open files with undo for all panels of gems | The panel for movements and the one for films need the same |
| 2026-12-24 | Proposed | The example project has a head of ICT-FaceKit | MIT, and it has the usual names of shapes. No CC0 one was found with as many |
| 2026-12-24 | Proposed | Films are a gem of their own, with `serde` and `serde_json` for their files. The gems for audio and effects are features of its client crate | A game without films carries nothing. Both crates are in the engine already |
| 2026-12-24 | Proposed | Everything in a film follows from its time alone | Going to a time in the editor shows what the game shows, and a film can be skipped. 1,000 people in a film take 0.094 ms in a tick (`cargo bench -p ae-gem-film`, M4) |
| 2026-12-24 | Proposed | Cameras of films are in the file of the film, and the camera of the game is seen from there through `Elsewhere` | Nothing has to be put into the scene, no script of a camera has to know about films, and the way back is always right |
| 2026-12-24 | Proposed | `Waits` lets all scripts of an entity rest from outside | A film must be able to do it without knowing the scripts |
| 2026-12-24 | Proposed | The part `Effect` finds all `.avfx` files of the project by itself | Nobody has to number files in code to see one in a scene. A game that gives its own list keeps it |
| 2026-12-24 | Proposed | Each graph of materials is a kind with its own shader, drawn with its own indirect call. Materials of a kind only have other values | 16 kinds cost nothing measurable for 10,000 boxes with 1,000 materials (`cargo bench -p ae-render --bench kinds`, M4) |
| 2026-12-24 | Proposed | Triangles of Regolith meshes are sorted by kind after they are chosen | A cell can have several kinds, so cells cannot be sorted. A brainstorm with EGM advised ranges with an upper bound and another format of cells. Sorting leaves the format as it is, and takes 0.5 ms for 1.2 million triangles (same benchmark) |
| 2026-12-24 | Proposed | No depth pass before the solid surfaces yet | Nothing has measured that costly materials need it. It is to be measured when see-through materials come |
| 2026-12-24 | Proposed | `serde` and `serde_json` in `ae-gem-material-client` | Graphs are JSON files, as those of animation and films |
| 2026-12-24 | Proposed | `image` with PNG and JPEG in `ae-render` | Materials read pictures from files. `gltf` brings the same version along already |
| 2026-12-24 | Proposed | Files of materials in use are looked at while the game runs, one in every eighth picture | A change is seen at once, also from other programs. Without changes it costs 0.015 ms with 101 files, and 10,000 things that change a value of their own take 2.4 ms (`cargo bench -p ae-gem-material-client`, M4) |
| 2026-12-24 | Proposed | The panel "Material" draws graphs with `astra-nodegraph`, and shows the values of a node beside the graph | Materials flow one way, unlike states of animation, so its cards fit. Astra got a way to draw them in the colours of this editor, and to leave names and notes to the panel instead of dialogs |
| 2026-12-24 | Proposed | While a graph is edited, its numbers are words of the material and not constants of the shader | Another number is seen in 0.5 ms and not in 150 (`cargo bench -p ae-gem-material-client --bench change`, Apple M4). A game that only plays gets constants, which draw faster |
| 2026-12-24 | Proposed | The four pipelines of a kind are made at the same time, each on a thread | A new shader is there after 150 ms and not 254 (the same benchmark) |
| 2026-12-24 | Proposed | `tempfile` for the tests of `ae-gem-material-editor` | Its panel is clicked in a project of its own |
| 2026-12-24 | Proposed | Normal maps and depth work out from the picture how texture coordinates lie on a surface | Meshes carry no tangents, so corners stay small, and it works for any coordinates that a graph makes. Bumps and depth on a whole picture of 2560 x 1440 take 0.84 ms more (`cargo bench -p ae-gem-material-client --bench surfaces`, Apple M4) |
| 2026-12-24 | Proposed | A kind says whether it has holes, is seen from both sides, and how far it moves corners at most | Only those that need it pay. Those with holes are drawn last, and culling is widened by the largest way of all kinds, so nothing that moves vanishes at the edge |
| 2026-12-24 | Proposed | What moves corners is a second function of a graph, made of the nodes that lead to "Moved by" | Nodes that need neighbouring pixels are refused there with a message, instead of a shader that fails |
| 2026-12-24 | Proposed | Smaller versions of pictures with holes keep as many solid pixels as the first | Leaves do not get thinner and vanish with the distance |
| 2026-12-24 | Proposed | See-through surfaces are drawn without an order: lost light is summed up at four depths in each pixel | The GPU goes on drawing all of a kind at once, and nothing jumps where things cross. 10,000 boxes of glass take 3.3 ms, and the CPU does the same for one (`cargo bench -p ae-gem-material-client --bench surfaces`, Apple M4) |
| 2026-12-24 | Proposed | Still no depth pass before the solid surfaces | Solid scenes with many kinds are as fast as before see-through ones came. It is worth another look when plants are drawn in masses, whose holes cost a third more |
| 2026-12-24 | Proposed | Graphs inside of graphs are put in the place of their nodes, and are not functions in WGSL | Equal steps of layers are shared and unused ones fall away, and mistakes, live numbers and moved corners work as in one graph |
| 2026-12-24 | Proposed | Own nodes are WGSL files whose last function gives the pins. Gems use the same way | One way for people, projects and gems, written in any editor. The editor itself has none for code |
| 2026-12-25 | Proposed | Paint lies in blocks of space on the thing, and not in textures | It works on every model without coordinates for it, and takes memory only where the surface is. It does not follow bones |
| 2026-12-25 | Proposed | `miniz_oxide` in `ae-gem-material-client` | Files of paint get about 25 times smaller. `png` brings the same crate along already |
| 2026-12-25 | Proposed | Panels can give the pointer a tool in the scene (`Held`) | The editor does not know materials, but their brush works in its view. Other gems can use it too |
| 2026-12-25 | Proposed | Materials are put on before each picture, and not in each tick | They were not seen while a scene was only edited |
| 2026-12-25 | Proposed | `serde_json` for the tests of `ae-gem-material-editor`, and `ae-gem-material-client` for the example and benchmark of land | The brush is tried in a scene of its own, and land with a real material |
| 2026-12-25 | Proposed | `rust-toolchain.toml` names a version, 1.98.1, and not `stable` | CI got Rust 1.101 by itself, whose clippy has new rules, and failed on code that had passed. Now everybody has the same one |
| 2026-12-25 | Required | Work in the scene is done in modes, and graphs open in screens of their own, as in Unreal | The user found the panels confusing. Brushes are only seen while their mode is on (`Panel::mode`), and a file has a tab beside the scene (`Panel::own_screen`) |
| 2026-12-25 | Required | Terrain gets a mode of its own, import from common files, tiles, and sizes up to that of a planet | The user asked for it. The stages are in `docs/terrain.md` |
| 2026-12-25 | Proposed | Land without files is level, and changes lie over the files until they are saved | 512 × 512 km are made in 51 ms and take 4.6 MB with one hill (`gems/terrain/shared/tests/sculpt.rs`). A touch of a brush of 100 m takes 0.4 to 1.3 ms, and one of 1 km 11 to 131 ms (`cargo bench -p ae-gem-terrain --bench sculpt`, Apple M4) |
| 2026-12-25 | Required | Everything that we start may use 4 GB of memory together | The user had to restart the computer. Heavy commands go through one queue that measures and ends them at 3.2 GB |
| 2026-12-25 | Proposed | Pages of land that nobody knows more about are not written, but made from coarser ones | A source with 30 m needs no files at 2 m. Edges depend only on what both pages have, so they meet (`gems/terrain/shared/tests/finer.rs`): 16 km² take less than 0.4 MB, and 34 MB if all pages were written in full |
| 2026-12-25 | Proposed | `flate2` and `tiff` in `ae-gem-terrain` | Pages are packed without loss, and elevation data of the real world comes as GeoTIFF, which is too large a format to read by ourselves. `png` brings `flate2` along already |
| 2026-12-25 | Required | Paint is not a mode above the scene any more | The user asked for it. Its button is beside the part "Paint" in the inspector |
| 2026-12-25 | Proposed | Scripts have steps over time, written as `async` blocks (`me.steps`) | It replaces "timers and messages in place of coroutines". There is still no async runtime and no unsafe code: a block never holds the script, it hands over a closure and gets the answer. Blocks that wait cost nothing |
| 2026-12-25 | Proposed | Scenes are read ahead in other threads, and a kind of part says with `PartKind::read_ahead` what it needs | The world takes in what was read for at most 3 ms in a tick or frame |
| 2026-12-25 | Proposed | Saved games hold only what is different from the scene, and gems add their own with `App::keep_in_games` | A scene that is changed later reaches old games, and they stay small. A saved game may only open scenes of its own project, as players pass such files on |
| 2026-12-25 | Proposed | Objects that stay when a scene opens are one of each name, and tags are a part with an index by word | A game that keeps its hero runs into two of them when it comes back to the first scene |
| 2026-12-25 | Proposed | Data assets are files of objects with a script of settings; curves, gradients and ranges are lists and groups | The editor makes, opens and chooses them already, and `Holds` needs no new kinds |
| 2026-12-25 | Proposed | A script that fails stops the game, unless the game says `Failing::Rests` | While a game is made a mistake should be seen; a player should not lose an evening to it |
| 2026-12-25 | Proposed | `glam` in `ae-world` has its feature `serde`, and `serde` in `ae-script` has `derive` | A script can save a `Vec3`. Both were in the tree already |
| 2026-12-25 | Required | The modes of the editor are Select, Terrain and Vegetation | The user asked for it. Vegetation should do what Foliage of Unreal does |
| 2026-12-25 | Proposed | Plants are no entities, and those that grow by rules are in no file | Half a million around the camera cost the CPU 0.2 ms in a frame (`gems/vegetation/client/benches/meadow.rs`, M4). A country of grass takes no room |
| 2026-12-25 | Proposed | Every painted plant stands on what lies below it, and a stroke is not bound to one object | A stroke that begins on a rock should go on over the grass |
| 2026-12-25 | Proposed | One kind of file for behaviours, `.abehaviour`, with states, choosing by scores and lists of tasks | A designer learns one thing and not three. Behaviours in code stay |
| 2026-12-25 | Proposed | Behaviours run on all cores, see the world as it was before, and what they change comes afterwards in the order of the entities | The same input gives the same result |
| 2026-12-25 | Proposed | Things that fly are free bodies that find their way without a map made before | The air is too large to store. They share trips, tasks and scripts with walkers |
| 2026-12-25 | Proposed | Navigation sorts requests and divides its work by a fixed number, not by that of the cores | Games differed from run to run before |
| 2026-12-25 | Proposed | `serde` and `serde_json` in `ae-gem-ai`, and `ae-gem-animation` with its feature `animation` | Behaviours are files, and their tasks start movements. All were in the workspace already |
| 2026-12-25 | Proposed | Leaves far away are loose triangles that join in pairs and keep their area, in steps that are made in advance and shared by all plants of a kind | A crown that is pulled into itself vanishes. How much a step covers is checked on the CPU, as leaves hide each other |
| 2026-12-25 | Proposed | `BLEND` in a model without any opacity is solid, and one that is nearly all or nothing gets holes | Many files of plants say `BLEND` for leaves that are not clear at all |
| 2026-12-25 | Proposed | A triangle of ground is not there if two of its corners are in a hole | It is closest to the hole that is drawn, and needs no triangles of its own |
| 2026-12-25 | Proposed | A road is drawn with one stroke and shapes the ground at once | It needs no object and no dialog. Moving it later needs layers of edits, which come with stage 4 of `docs/terrain.md` |
| 2026-12-25 | Proposed | The sectors of land belong to its changes, and not to its files alone | Land grows and shrinks while it is shown, and undo works for that too |
| 2026-12-25 | Proposed | States inside of states are laid out flat when a graph is checked | Running a graph costs the same with or without them |
| 2026-12-25 | Proposed | Hair, tails and capes are a spring for each joint, and what they must not go through is found from the mesh | Nobody sets up capsules by hand |
| 2026-12-25 | Proposed | A blow bends the body by springs over the finished pose, without physics | Thousands can be hit, and only who falls costs bodies in physics |
| 2026-12-25 | Proposed | A movement that arrives somewhere spreads the difference evenly over the time that is left | It is exact at the end, and right when the body is pushed on its way |
| 2026-12-25 | Proposed | Surfaces mirror the sky from one picture, with curves that we fitted ourselves and no table | It looks the same on every brand of GPU, and is made again only when the sky changes |
| 2026-12-25 | Proposed | What is near is mirrored only if the material asks for it, by rays through the picture | It costs 2.7 to 5.0 ms at 2560 × 1440 (`gems/material/client/benches/surfaces.rs`, M4). It cannot show what is not in the picture |
| 2026-12-25 | Proposed | Decals are boxes that are drawn after solid things | They cost only where they are, and thousands are one call |
| 2026-12-25 | Proposed | Choices in a material graph are made when its shader is made | What is not chosen costs nothing. The price is a new shader when the quality changes |
| 2026-12-25 | Proposed | `ae-gem-atmosphere-client` in the tests of `ae-gem-material-client` | Its gallery and benchmark need a sky to mirror |
| 2026-12-25 | Proposed | `ae-gem-physics` holds things in place that are slow enough to sleep but do not fall asleep | Rapier keeps a group awake while a contact in it comes and goes, such as a hand that trembles on the floor. Of 150 people who fell, 144 now sleep and cost nothing |
| 2026-12-25 | Proposed | Regolith is streamed by tracks with one number asked for and one floor, 256 MB at first | One jacaranda needs 217 MB instead of 456. There are no maps of residency, because of US 12,045,937 |
| 2026-12-25 | Proposed | Hidden things are left out in two turns: the last picture decides when something is drawn, never whether | Nothing is missing for a frame. Behind houses drawing takes up to 45% less time (`plants` bench, M4) |
| 2026-12-25 | Proposed | Shadows of the sun are four fixed squares around the camera, up to 1,094 m | Edges stand still when the camera turns. A forest of 10,000 ferns takes 1.1 ms, one of large trees 4.6 ms (`plants` bench, M4) |
| 2026-12-25 | Proposed | No compute path for tiny triangles | The card itself is faster on the M4 at every size (`tiny` bench). To be measured again on NVIDIA and AMD |

## Open items

**To decide**

- **Machines.** Choose the typical, minimum and server machines, and get access to a Windows and a Linux PC for windowed tests.
- **Names.** Check that `astra-engine` and the `ae-` crate names are free on crates.io before anything is published.
- **Intel Macs.** They are left out above. Confirm that this is acceptable.

**To find out**

- **Things that tremble when the camera moves.** Put off on 2026-12-24. Upright and level edges jump by whole pixels, as the filter for edges cannot know where in a pixel they run; `docs/architecture.md` describes it. To try: remember the distance to the edge while drawing, and if that is not enough, MSAA as a setting. Clouds were seen to tremble too. That has not been measured, and the picture kept from earlier frames is only a suspicion. Compare a walk past them with exact pictures.
- **Astra Terrain as a library.** It is an application today. Using its nodes to generate land on a server would need its evaluation split into a crate without a window. Decide before M6.
- **Hot patching on Windows and Linux.** It was only tried on macOS.
