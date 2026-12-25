# Architecture

How the engine is built today. `PROJECT.md` has the goals and what is planned; this file describes what exists. M0 is done; M1 is built and waits for checks on real Windows and Linux machines. M2 is built and measured on an M4 only.

## Crates

| Layer | Crate | Owns | On a server |
|---|---|---|---|
| 1 | `ae-core` | Tick clock, logging | yes |
| 2 | `ae-ecs` | The choice and version of `bevy_ecs`, re-exported | yes |
| 3 | `ae-app` | `App`, the `Gem` contract, schedules, headless runner, time per gem | yes |
| 4 | `ae-world` | `Transform`, `Sector`, `Position` | yes |
| 4 | `ae-input` | What the player presses, as data. It stays empty on a server | yes |
| 5 | `ae-look` | Cameras, lamps, what is hidden and what moves smoothly, as data | yes |
| 5 | `ae-platform` | The main window, the devices that fill in `Input`, the event loop | no |
| 6 | `ae-render` | GPU device, render graph, scene | no |
| 6 | `ae-scene` | Scene files, the kinds of parts, the entities that a scene becomes | yes |
| 7 | `ae-script` | Scripts: behaviour for single objects, with `start`, `update` and `fixed_update` | yes |
| 7 | `ae-scene-client` | The meshes of the shapes and models of a scene | no |
| 7 | `samples/*` | Small games that show how to use the engine. Like gems, they use the facades, and gems too | unless the name ends in `-client` |
| 7 | `gems/*` | Optional features. Those that end in `-editor` are panels for `ae-editor` and stand above it | unless the name ends in `-client` or `-editor` |
| 8 | `astra-engine` | Facade: what games and gems depend on | yes |
| 9 | `astra-engine-client` | Facade for programs with a window; connects window and renderer | no |
| 10 | `ae-cli` | The `ae` command | no |
| 10 | `ae-editor` | The editor library, built with Astra | no |

`ae-asset` of layer 4 is planned and does not exist yet. `crates/astra-engine/tests/layering.rs` enforces the table:

- A crate depends only on lower layers, and never on a gem.
- A gem depends on a facade and on other gems, like a gem from outside. Only an `-editor` crate may also use `ae-editor`, to which it adds a panel. This is why the facades cannot re-export gems. There are two, `astra-engine` for servers and shared crates and `astra-engine-client` for the rest, because a Cargo feature could bring the renderer into a server.
- Nothing that a server may contain pulls in graphics, windows, audio or the GUI, on any system.

Tests, examples and benchmarks may use any layer. Change the test and this table together.

## Application

An `App` is one ECS world, its schedules and the gems both came from.

1. `add_gem` collects gems.
2. `build` sorts them, requirements first and otherwise by type path, so the order of adding never matters. Everything wrong is reported at once: missing, duplicate and circular requirements.
3. Each gem's `build` adds systems and resources.
4. `Startup` runs once, then `FixedUpdate` every tick, and `FixedLast` at the end of each for what records the result.
5. With a window, `Update` and then `Render` run every frame, after the ticks that were due. `FrameTime::fraction` says how far to blend between the last two ticks. `FrameTime::delta` in a window is not the measured time but an even one: screens show pictures at even distances, while frames start unevenly.

A gem can replace the loop with `set_runner`; `ae-platform` does, because the system's event loop has to be in charge. A hidden window is not paced by the screen, so the loop then waits about 16 ms per frame by itself. Frames start unevenly but are shown evenly, so `Pace` evens out their times. The editor uses it too for the game that it shows.

`run` follows real time and `run_ticks` goes as fast as possible, for tests. After a stall, `run` catches up at most 5 ticks and counts the rest as dropped; otherwise a slow server would fall further behind with each step.

### Hot patching

With the feature `hot-patching`, and started by `dx serve --hot-patch`, an application takes on changed systems while it runs. `dx` compiles the change and sends it, and `App` tells Bevy between schedules. The feature is off by default, so nothing of it is in ordinary builds.

Tried on 2026-12-22 on macOS with dioxus-cli 0.8.0-alpha.4: changes to ordinary systems arrived both in the client crate and in the shared crate, in the same process and without losing state. The documentation of `subsecond` says that only the crate with `main.rs` is patched, which was not so. Not tried: Windows, Linux, and changes inside the engine's own crates. Changing the layout of a type needs a restart.

### One application per region

From M3 a process hosts many regions. Each will be an `App` of its own, built from the same gems, and a test already runs two on different threads. For gems this means:

- `Gem::build` can run more than once in a process.
- State belongs in the world, never in a `static` or in the gem.
- An `Entity` means nothing in another world.

### Systems run in turn

`App` gives every schedule Bevy's single-threaded executor. Measured with `cargo bench -p ae-app` on an Apple M4, on 2026-12-22, with eight small systems that never conflict (the best case for threads):

| One world | In turn | In turn, gems timed | On threads |
|---|---|---|---|
| 10 entities | 0.35 µs | 0.59 µs | 8.43 µs |
| 1,000 | 6.21 µs | 6.37 µs | 14.68 µs |
| 10,000 | 57.98 µs | 58.25 µs | 41.31 µs |
| 100,000 | 572.33 µs | 573.88 µs | 154.49 µs |

| Many worlds | In turn | Side by side on threads |
|---|---|---|
| 64 × 160 entities | 90.14 µs | 48.66 µs |
| 256 × 40 | 170.78 µs | 70.23 µs |
| 16 × 5,000 | 472.62 µs | 141.10 µs |

So parallelism comes from running regions side by side, and within a heavy system from `par_iter`. The cost is a single large world: from about 10,000 entities on, threads would win. If a real workload misses its budget for this reason, let the application choose the executor per schedule. Gems never choose.

### Time per gem

`App` notes which systems each gem adds and, before the first run, wraps them in a timer with Bevy's `AdapterSystem`. `GemTimes` holds the totals. Timing is on in debug builds and whenever a gem asks for it, such as `ae-gem-diagnostics`; when off, nothing is wrapped.

- Applying commands, run conditions and observers are not counted.
- Wrapping after a schedule has run would lose the record of what a system accesses. `App::build` is the only place that does it.
- It uses public but little documented parts of Bevy's schedule graph. Check `gem_time.rs` first when upgrading Bevy.

### Allocations

After warm-up, a steady tick allocates and reallocates nothing, with or without timing; `crates/ae-app/tests/allocations.rs` checks it with commands, component changes and spawning. Handing work to threads does allocate, per task and never per entity.

## Bevy's derives

`#[derive(Component)]` and its relatives refer to a module named `bevy_ecs`. The preludes bring it into scope, so a crate that depends only on `astra-engine` can use them after `use astra_engine::prelude::*;`. `tests/outside` proves it.

## From window to picture

`ae-render` knows nothing of windows and `ae-platform` nothing of drawing. `ClientGem` in `astra-engine-client` connects them: in the first frame it creates the device for the open window, runs the schedule `RenderStartup`, in which gems add their passes, and from then on records the graph every frame. The stages of `Render` are the sets in `RenderSet`.

## Render graph

Passes say which textures they read and write, and `RenderGraph` works out the rest:

- `after` and `before` name other passes and always hold. The name of an absent pass is ignored, since its gem may be left out.
- Passes that write the same texture run in the order they were added, and readers run after all writers, unless a name says otherwise.
- A pass that reads a texture before anything has filled it is a mistake, and the graph says so.
- A pass whose output nobody needs is dropped, unless it is marked `always`.
- Textures of the same description share memory when they are not in use at the same time.

**Light and tone.** Everything in the scene is drawn into the texture `COLOR_TEXTURE`, in which light can be much brighter than a screen. The pass `tone` multiplies it by `Look::exposure` and turns it into colours of the screen, with "PBR Neutral" of the Khronos Group: it leaves ordinary colours nearly as they are and only presses very bright ones together. A little noise hides bands in skies. What lies over the picture, such as an interface, is drawn to the screen after that pass. `Tone::Plain` is for tools and tests that need exact colours.

**Edges.** After tone mapping, the same pass smooths the stairs of edges; `Look::edges` is `Off`, `Fast` or `Smooth`, the default. Where neighbours differ, it follows the line between them to both ends, works out where the true edge runs, and mixes in that much of the neighbour's light. A difference counts if depth bends there, so something ends, or if it is very strong, as with foam. Ripples and textures stay exactly as they are. Nothing depends on earlier frames. What is drawn after `tone` stays sharp, and `Tone::Plain` leaves edges alone. On an Apple M4 at 2560 × 1440 it takes 0.2 to 0.5 ms more for land and sea, and 0.8 ms for 10,000 small boxes (2026-12-23, shared machine). `cargo bench -p ae-render -- edges` measures it for fields of boxes. Details smaller than a pixel still shimmer. Edges that are exactly upright or level stay hard, as nothing in the finished picture tells where in a pixel they run. When the camera goes past them they jump by whole pixels, each at another time, and gaps of a few pixels change their width.

**Times.** After `RenderGraph::time_passes`, `times` says when each pass began and ended on the GPU, for passes that hand on `PassContext::timing`. On Apple's GPUs the first half of a pass runs beside the pass before it, so passes overlap and their times do not add up; the end of the last one is what counts. `cargo bench -p ae-gem-terrain-client --bench flight -- passes`, two runs on an Apple M4 at 2560 × 1440 on 2026-12-22: land and tone mapping together take 2.4 and 2.7 ms in the median.

The planning in `graph/plan.rs` knows nothing of the GPU and is tested without one. It runs when passes or the size of the screen change, not every frame.

`Picture::draw` renders a frame into memory, which is how tests look at the result. They are skipped with a message on a machine without a GPU; `AE_REQUIRE_GPU=1` turns that into a failure, and CI sets it on Linux.

## Places

An entity has a `Sector`, two `i32`, and a `Transform` relative to the middle of that sector. Sectors are squares of 1,024 m, so a `Transform` never holds large numbers. `Position` is the same as one value; subtracting two gives the way between them. There is no conversion to one large vector on purpose.

`WorldGem` moves entities that left their sector to the next one, in `FixedLast`. `ClientGem` contains it, and a server adds it itself. A system that records places in `FixedLast` runs after the set `Settle`.

On the GPU an instance names its sector in a list, and each frame gets the way from the camera's sector to each of them, 8 bytes per sector. So a scene is drawn the same everywhere: a test compares pictures at the origin, a million kilometres away and near the limit of `i32`, and they are equal in every pixel.

## Input

`Input` has the state of keyboard, mouse and gamepads in this frame. Each gamepad has a place, counted from 0, and one that is connected again gets the first free place. All input is let go when the window loses focus. The gamepad code comes from `gilrs` and has not been tried with a real gamepad yet.

## Network

`gems/net` connects clients and a server over QUIC. It has one crate, without graphics, because simulated clients run without a window too.

- **Links.** A `Host` runs on two threads of its own. The world of the server has a `ServerLink` and that of a client a `ClientLink`; both are bounded queues, and nothing in a tick waits.
- **Messages** arrive once and in order, on one stream. A client that lets 1,024 of them pile up is disconnected, because none may get lost. **Datagrams** can get lost, and are dropped when they pile up.
- **Greeting.** A client sends the version of the protocol, a hash of the types and a token. The game's own check turns the token into a `PlayerId`. Whoever is refused is told why, and the world never sees them. Nobody is let in until a game sets the check.
- **Limits.** Clients, bytes per message, messages and datagrams per second, and the time for the greeting. An address has to prove itself before it costs memory.
- **Certificates.** A client trusts one certificate that it was given. Public certificate authorities are not supported yet.

- **Rehearsal.** Connects the same links without a network, with delay, jitter and loss. The same steps always have the same result, so tests of a bad network can be repeated.

`gems/replication` shows entities with `Replicated` to clients. A game names the components that travel, with `app.replicate::<Health>("game/health", 1)`; `app.protocol(1)` hashes the names and versions for the greeting.

- **Appearing and disappearing** go by message. Changes go by datagram, but only after the client has confirmed the message that showed the entity.
- **Until it is confirmed.** The server keeps the newest values once, and for each client and entity 16 bytes: which tick the client has confirmed. It sends what has changed since then, again after a round trip without an answer. There is no history of old values.
- **Per component.** A client remembers for each component which tick it is from. What does not fit into a datagram goes by message, and newer datagrams can overtake that.
- **Places** are rounded to 8 mm sideways and in height, relative to the sector.
- **Nobody is trusted.** Reading returns errors. A client that sends something damaged is disconnected.

**What a client gets to know.** Each client is an entity with a `Player`, and the game gives it a `Viewpoint` with a radius.

- **Near.** A grid with cells of 128 m, made anew in every tick, finds what is within the radius. Each client looks around every fourth tick, and gets entities that are new in the world at once. Things disappear a tenth further away than they appear, so nothing flickers at the edge. An entity without a place is near everyone.
- **Allowed.** An entity with an `Audience` is only for players in one of its `Groups`, of which a world can have 64. This is checked before anything is written, so nothing about it is sent to others.
- **Private.** `app.replicate_with::<Bag>("game/bag", 1, Rules::to(To::Owner))` sends a component only to the `Owner` of the entity, and `To::Allies` also to players with one of its `Allies`. To the others not even its existence is told, or that it changes. Who loses the right loses the component.
- **Seldom.** `Rules::default().at_most(2.0)` counts a new value at most twice per second. The last one always arrives.
- **Important.** `Importance` makes news about an entity more urgent than its distance does.
- **Budget.** A client gets 32 KB/s, with 60 bytes for what the network adds to each datagram and message. What waits longest and is nearest goes first. Everything gets its turn, and what waits is sent with the values that it has then. New entities take at most half while others have changed.
- **Not counted:** confirmations of QUIC, and messages that it sends again.

Measured with `cargo bench -p ae-gem-replication` on an Apple M4 with 8 threads, on 2026-12-22: 10,000 walking entities and 500 clients with about 1,000 of them in view, 50 ms each way and 2% loss. The network is pretended, so the work of QUIC is missing.

| Threads | Tick, median | 99% | Longest | Sent to a client |
|---|---|---|---|---|
| 1 | 4.54 ms | 4.77 ms | 5.03 ms | 32.0 KB/s |
| 4 | 3.06 ms | 3.38 ms | 3.48 ms | 32.0 KB/s |
| 8 | 2.71 ms | 2.96 ms | 4.17 ms | 32.0 KB/s |

Nearly all of the time goes into looking at what each client knows, half a million times per tick. So that is kept close together: what a client knows in one list, what decides about an entity in 40 bytes, and places as whole numbers. Before that, one thread took 7.18 ms.

**Presets.** `app.preset(Preset::shooter())` sets the tick rate, the budget and how much the distance counts. There is one for strategy games, MMORPGs and shooters. A game changes any value, and the engine does not remember which preset it was. The tick rate is part of what the greeting compares.

| Preset | Ticks per second | Budget | Focus on what is near |
|---|---|---|---|
| `strategy` | 20 | 32 KB/s | 3 |
| `mmorpg` | 20 | 32 KB/s | 10 |
| `shooter` | 60 | 64 KB/s | 5 |

With `SCENE=shooter` the benchmark runs 100 players and 300 moving entities within a square of 2 km, on the same machine and with 8 threads: 0.17 ms per tick in the median and 0.21 ms for the 99th percentile, of 16.7 ms. What is within 500 m is up to 51 ms old for 95%, and further away 84 ms, with one tick of delay in the network.

The budget decides how old the things are that a client sees. After joining, 95% of 1,100 entities are there within a second.

| Distance | Entities | Age, median | 95% |
|---|---|---|---|
| up to 64 m | 15 | 51 ms | 198 ms |
| up to 128 m | 47 | 102 ms | 299 ms |
| up to 256 m | 189 | 201 ms | 451 ms |
| up to 512 m | 756 | 398 ms | 849 ms |

A tick still allocates: one buffer per datagram and message, and the tasks for the threads.

**Commands and events.** `app.command::<Move>("game/move", 1, 20)` lets players send one with `ToServer`, and rules read it as `FromPlayer<Move>`. `ToPlayers` sends events the other way. Both arrive once and in order within their type, and travel at the end of the tick.

- **Limits.** Each player has a limit per second for each type. What is above it is ignored, so a burst of clicks does not disconnect anyone. The limits of the `net` gem, which do disconnect, are above that.
- **Targets.** A command names an entity by its `NetId`. `Sight` only finds it if the player sees it, so guessing names reveals nothing. Whether they may give it orders is a rule of the game.
- **Events** arrive with or after the entities that appeared in the same tick, and count towards the budget.

**Prediction.** A game that lets players move a character directly names a component with `app.drive::<Walker>("game/walker", 1)`. The server gives an entity to a client with `DrivenBy`, and the game puts what the player does into `Pilot<Walker>`. A game without this sends not one byte more.

- **One step for both.** `Drive::step` moves the character for one tick. Server and client run the same code, and the client runs it again for ticks that have passed. It gets the world to read only, so repeating it cannot fire a shot twice: that would not compile.
- **Ahead.** The client is as far ahead of the server that its inputs arrive about two ticks before they are needed. The server says how early they were, and the client's clock runs up to 5% faster or slower (`TickPace`).
- **Inputs** go in the datagram that confirms what has arrived, each four times, so that single losses do not matter. When none comes, the server repeats the last one for a quarter of a second, without what counts once, such as a jump.
- **Corrections.** With every tick the server sends the exact state of the character. The client starts again from there and repeats its inputs since then. What it shows glides to the new place within about 0.1 s, or jumps if that is more than 5 m away.
- **Cheating.** Each input is for one tick, and the server takes one step per tick, whatever arrives. So sending more, sending faster or holding inputs back makes nobody faster. `Drive::check` makes an input safe before it is used. The server never uses a place that a client names.
- **Not included:** other characters are shown a little in the past and cannot be predicted, so two of them can seem to overlap. Vehicles with several parts, and rewinding the server to check a hit, are not there yet.

In tests with 80 to 100 ms each way and 2% loss, a character moves in the tick of the key press and needs no correction in ten seconds. The client repeats 9 steps per tick at 20 ticks per second, and 17 at 60. A clock that is 2% too slow is made up for.

**Smooth movement.** A client shows an entity between the last two places that it got, a little behind the server. This runs once per tick; `Smooth` of the renderer adds the frames between ticks.

- **A delay for each entity,** one tick more than the longest gap between its updates lately. Things nearby are shown sooner than those far away, which get fewer updates.
- **When an update is lost,** an entity waits and then goes on from where it stands, at most 1.3 times as fast. It is never put ahead at once, and its path is not guessed.
- **Standing and jumping.** One that stood still starts at once when it moves. A way of more than 256 m between two updates is a jump.
- **Simulated clients** switch it off with `ClientSettings`.

With 2% loss, 100 to 200 ms each way and a quarter of the usual budget, a walking unit stops in fewer than 1% of the ticks, and what is near is shown 6 ticks behind the server, of which 3 are the network. Commands take effect as late as that too; what a player moves directly is predicted.

**Lines that lose packets.** Congestion control is `Congestion::Steady`: CUBIC with at least 32 KB under way, because CUBIC alone takes every loss for a full line. If nothing arrives any more, the floor does not count. Measured with `stroll-bots` through 100 ms each way on an Apple M4, on 2026-12-22, for 25 s each:

| | Longest silence, median | Largest correction |
|---|---|---|
| CUBIC, 2% loss, 60 players | 200 ms | 179 cm |
| BBR, 2% loss, 60 players | 33 ms | 0 |
| `Steady`, 2% loss, 60 players | 33 ms | 0 |
| `Steady`, 5% loss, 60 players | 33 ms | 0 |
| `Steady`, 2% loss, 150 players | 33 ms | 20 cm |

A packet that is lost while connecting is sent again after 0.3 s and not after 1 s, and there are 10 s to get in. With `cargo bench -p ae-gem-net --bench join`, the slowest of 1,000 players got in after 2.4 s at 2% loss, and before after 4.4 s; at 10% loss all get in, and before 6 did not.

To try it with any game, on every system and without special rights:

```sh
cargo run --release -p ae-gem-net --example bad-network -- 127.0.0.1:7779 127.0.0.1:7778 100 2
```

Clients that connect to the first address reach the server at the second one, 100 ms later each way and with 2% loss.

**Damaged data.** In `tests/damage.rs` of the replication gem, someone sits between clients and the server during a game and changes what they send: flipped bits, cut or repeated parts, impossible numbers, and pieces of other messages. Nobody may crash, and a player beside them must not notice. The usual run takes a few seconds. `SEED=7 ROUNDS=100000 cargo test --release -p ae-gem-replication --test damage` looks further. On 2026-12-22, eight runs of 25,000 rounds in each direction found that a client calculated wrongly with impossible tick numbers, which are refused now, and nothing on the server. QUIC itself and what a game does with its own commands are not part of this.

**The sample `samples/skirmish`** has a server, a client and simulated players around shared rules. Each player has five units and sends them around, between others that wander.

```sh
cargo run --release -p skirmish-server
cargo run --release -p skirmish-client -- --player 1
cargo run --release -p skirmish-client -- --player 2
cargo run --release -p skirmish-bots -- --players 500
```

Measured on an Apple M4, on 2026-12-22, over QUIC on one machine, with 12,500 units and 500 players, who ran on the same machine: the tick of the server took 8.7 ms in the median and up to 14 ms in the 99th percentile, no tick was dropped, and each player got 31.8 KB/s with all headers. Nobody lost the connection.

The workflow `Load` does the same on Linux, with 2% loss each way, on a shared machine with 4 cores that also runs the players. On 2026-12-22, for 60 s each:

| Delay each way | Congestion | Lost connections | Received by each | Longest silence, 99% | Tick, median |
|---|---|---|---|---|---|
| 50 ms | Cubic | 0 | 31.9 KB/s | 200 ms | 16 ms |
| 50 ms | BBR | 0 | 31.8 KB/s | 150 ms | 24 ms |
| 100 ms | Cubic | 0 | 31.5 KB/s | 400 ms | 31 ms |
| 100 ms | BBR | 0 | 31.5 KB/s | 150 ms | 25 ms |
| 50 ms | Steady | 0 | 31.2 KB/s | 100 ms | 17 ms |
| 100 ms | Steady | 0 | 31.7 KB/s | 150 ms | 19 ms |

The last two rows are from a later run, after `Steady` had become the default. In one run before that, 1 of 500 players was missing from the start in both rows with BBR. Lost packets while connecting are the likely reason, but the logs do not prove it. Since connecting became more patient, there was one run, and nobody was missing.

No tick was skipped. The slowest ticks took longer: the 99th percentile was 20 to 68 ms, and a tick has 50 ms. Before the server tick was made faster on the same day, the median was 45 to 70 ms and three of the four runs skipped ticks. The benchmark `server-tick` alone, without real connections, takes 6.3 ms in the median and 7.6 ms in the 99th percentile there; before, it took 21 and 26 ms. The runs get different machines, so small differences mean nothing. The target for `server-tick` needs a server with 8 cores of its own, which has not been measured.

**The sample `samples/stroll`** is about prediction and many worlds: characters that walk, jump and run into pillars at 60 ticks per second. A gate in the town leads to a room for up to four players, and back. Gold that they find there comes along. The client can run a server of its own behind a pretended network, here with 100 ms each way and 2% loss:

```sh
cargo run --release -p stroll-client -- --delay 100 --loss 2
```

Every five seconds it says how many ticks it is ahead and how large the largest correction was. There, it was 17 ticks ahead and needed none. With `stroll-server` and `--player` it works like the other sample. Characters walk through each other. The town consists of two regions, with a red line on the ground where they meet, and villagers who walk over it.

`stroll-bots` are simulated players who go from world to world over real connections: a third to and fro over the border, a third through the gate for gold, and the others walk around. Measured on an Apple M4, on 2026-12-22, with 500 players on the same machine for 40 s at 60 ticks per second: 3,421 times through the gate and 356 times over the border, with up to 39 worlds. Nobody lost the connection, the character or any gold, and no tick was skipped. A region with 310 players took 1.5 ms in the median, and up to 6.2 ms in the 99th percentile, of 16.7 ms. At a gate, a player had no character for up to 150 ms. 99% of the ticks needed no correction, and the largest was 45 cm. The workflow `Load` does the same with a bad network.

On Linux as above, with 2% loss and 150 players for 60 s, on 2026-12-22:

| Delay each way | Through the gate | Over the border | Lost players or gold | Longest silence, median | Largest correction |
|---|---|---|---|---|---|
| 50 ms, before `Steady` | 1,269 | 159 | 0 | 100 ms | 91 cm |
| 50 ms | 1,340 | 168 | 0 | 33 ms | 0 |
| 100 ms, before `Steady` | 992 | 159 | 0 | 183 ms | 208 cm |
| 100 ms | 1,216 | 159 | 0 | 33 ms | 0.1 cm |

**Watching a server.** `gems/status` opens a small page. `/health` answers 200, or 503 when none of the worlds has done a tick for five seconds, so that a server that hangs can be started again. One world that hangs beside others that run does not count, because a new start would throw everyone out; `ae_last_tick_age_seconds` shows it. `/metrics` has numbers for Prometheus: worlds, players, skipped ticks, and how long ticks take. Worlds of one kind are counted together, so rooms that come and go do not make the list longer.

It is off until a server asks for it, and has no password, so it belongs on a private address. One thread answers one request at a time and waits at most a second for each. `cargo bench -p ae-gem-status --bench status`: 65 ns more per tick on an Apple M4. The servers of both samples, and those that `ae new` makes, take `--status 127.0.0.1:9100`.

**Stopping.** `StopGem` ends a server after the current tick on Ctrl+C or `SIGTERM`, and its clients are told. With several worlds, `StopSignal` and `Worlds::close_all` do that. Asked a second time, the process ends at once.

### Many worlds

`Worlds` in the `net` gem runs several worlds behind one `Host`. It takes all connections and gives each world a `ServerLink` with its own players, so a world and its gems do not know that there are others. A game with one world does not use it, and nothing changes for it.

- **Channels** are several worlds of one kind. The game chooses where a player enters, for example the emptiest.
- **Rooms** are opened while the server runs, and close themselves with `ExitRequest` or from outside. Each kind has a number of places.
- **A panic** ends only its world. The world is thrown away and nothing in it is used again, because it can be half changed. Its players are disconnected, and the others do not miss a tick. What was in it is lost until there is durable storage (M6). A stack overflow, a lack of memory or `panic = "abort"` still stops the whole process.
- **One connection per player.** A second one ends the first, also in a game with one world, and the old one leaves before the new one joins.
- **A lost connection** keeps its place for a minute, and the player comes back to the same world.
- All worlds of a `Host` have the same types and tick rate, because one client plays in all of them. The rate is checked, the types are not.

**Moving a player.** A rule calls `ServerLink::travel`, and can open the world for it with `ServerLink::open`. The connection stays. Components of the `Player` entity that were named with `travels` go along; everything else stays, and the usual rules for players who leave and join do the rest.

1. The other world keeps a place, or the rule reads `Refused`.
2. The player gets `Leaving` for one tick, the last moment to write something into what travels.
3. At the end of that tick, the world packs these components and removes the player in the same step. From here on `Worlds` has them.
4. The client gets an empty message as a mark, and forgets the old world. It answers with the same mark; until then its messages are about the old world and are ignored. Every datagram begins with a byte that counts the worlds, so late ones are recognised.
5. The next world takes the player in. `Worlds` forgets its copy only after that tick has ended well. If the world panics before, the player is disconnected and finds everything where they were before.

So what travels has one owner at every moment. It can be lost with a world that panics, and never exists twice. The same way is used when a connection is lost: what the player had waits with their place. A test does this at random for 3,000 ticks with 10% loss, disconnects and second logins, and again with panics.

The byte in each datagram is the only cost for a game with one world.

**Threads.** `Worlds::run` has one thread that owns all connections and plans, and as many others as there are cores. When a world is due, it is passed to a free thread as a value and comes back after its tick. So only one thread can ever have it, and there is no lock around a world. New worlds are also built there. A slow world only holds up the thread that has it; one that never returns keeps that thread for good. `Worlds::step` runs all worlds in turn, for tests.

`cargo bench -p ae-gem-net --bench worlds` has 200 rooms that compute for 0.5 ms in each of 20 ticks per second, without players, and says how late their ticks begin. On an Apple M4 with 10 cores, on 2026-12-22, one run of 4 s each:

| Threads | All quick: median, 99% | One more world with 200 ms per tick |
|---|---|---|
| 1 | Too slow, ticks are skipped | Too slow, ticks are skipped |
| 4 | 1.6 ms, 4.9 ms | 6.9 ms, 11.3 ms |
| 10 | 3.5 ms, 7.5 ms | 2.6 ms, 3.7 ms |

From four threads on, no tick was skipped. All rooms are due at nearly the same time here, which is the worst case. Many rooms with real players and real connections are not measured yet.

**Over a border.** `ServerLink::cross` is for two regions of one map. In contrast to `travel`, the client is told nothing and keeps everything that it has.

- **What goes along** is what the server knows about this client (which entities it has, and the numbers of messages and datagrams), the entity that it moves with the inputs that wait, and what `travels`. Replicated components of that entity go along by themselves. Those that only the server knows need `crosses`, and others are lost.
- **What the client says** in the meantime is kept for the next region, so nothing is lost or comes twice.
- **Time.** Each region counts its own ticks, and they do not tick at the same moment. The count that the client sees follows the real time. If its next tick has not come yet, it waits for one tick; if the way took longer, up to four steps are made up for. So nobody gets faster by going back and forth.
- **Rules.** The new `Player` has `Crossed`, and a rule that makes characters for new players has to leave these out. There is no `Leaving`.

A test walks between two regions for 20 seconds, with 2% loss, at 20 and 60 ticks per second, and with tick numbers up to 5,000 apart. The client keeps every entity, each command arrives once and in order, and the largest correction was 4 mm. Another one crosses 2,900 times at random, mixed with doors, lost connections and second logins, and again with 47 panics: nothing was there twice, and without panics nothing was lost.

**A map of regions.** A `Map` is cut into areas, and each world gets a `Region` with one of them. The rest happens by itself:

- **Seeing.** In every tick, each region publishes what is near its neighbours, in the form in which it goes to clients. The neighbours keep the newest of these pictures beside their own entities. A picture is always complete, so nothing can get out of step. What is in it is no entity there: rules do not find it, and `Sight` does not either. Who may know what is passed on and checked as usual.
- **Names** come from blocks that all regions of a map share, so an entity keeps its name.
- **Crossing.** A character that is 8 m behind the border goes to the next region, at most once per second. Entities with `Roams`, such as monsters, do so as well. In the old region the entity becomes a part of the picture in the same step, so nobody sees a gap. Each crossing is counted, so an old picture never wins over a new one.
- **A panic** ends one region. What it had disappears for the others, and the border to it becomes the end of the map.

A test has four regions around one corner, two players who walk over the borders, one who watches, and 40 monsters. In 90 seconds there are 35 crossings by players and 240 by monsters, with 2% loss. In every tick, each client sees everything within its radius, no entity is replaced or jumps, and private values only reach their owner. Another test runs the regions on several threads in real time for ten seconds.

`cargo bench -p ae-gem-replication --bench regions` compares it with one large world: 10,000 walking entities on 4 km by 4 km and 500 clients who see 256 m far, with one thread for each world. On an Apple M4, on 2026-12-22, time per tick, median and 99%:

| | One world | Four regions, all together | The largest of the four |
|---|---|---|---|
| Spread evenly | 2.23 ms, 2.44 ms | 2.45 ms, 2.67 ms | 0.63 ms, 0.74 ms |
| Half of all around the corner | 3.67 ms, 4.13 ms | 4.29 ms, 4.56 ms | 1.10 ms, 1.23 ms |

So regions cost a little more, and are worth it when one thread is not enough. A map that one world can handle should stay one.

**Limits.** Nothing can act over a border: no hit, push or trade, and monsters do not see players on the other side. So borders belong into quiet terrain for now. Events of rules reach only players of the same region. What blocks characters has to be there on both sides. An entity with parts, such as a cart with riders, cannot cross together yet. When a region panics just after someone came, the character is made anew, while what `travels` is kept. All regions of a map run in one process until M9.

**Doors.** `cargo bench -p ae-gem-replication --bench border` shows what one sees with `travel`, with 50 ms each way and 2% loss, on 2026-12-22: nothing at all for 50 ms, and then 95% of what is near after 0.1 s with 200 entities, 0.75 s with 1,000 and 2.6 s with 3,000. It is the budget of bytes that takes this time. For the door of a dungeon that is fine.

## Terrain

`gems/terrain/shared` has the files, the import and questions about heights; `gems/terrain/client` loads and draws.

- **Pages.** Land is cut into pages of 128 × 128 quads at eight levels. Level 0 has quads of 2 m, a page of level 2 is as large as a sector, and one of level 7 is 32 km wide. In the memory a page has 100 KB: heights as `u16`, normals, and the weights of eight ground layers. The land has one scale for its heights, with steps between 1/64 m and 1 m.
- **Cooking.** `cook` turns any `Source` into files. Coarse pages take every second height, and averages of normals and weights that look into the neighbours, so equal places have equal values in all pages.
- **Files.** `land.index` has the scale and rows of sectors. Pages lie together in blocks of 21, each packed by itself: heights as the difference to a plane through their neighbours, normals to the slope of the heights, weights to the pixel before (`pack.rs`). A checksum finds damage.
- **Finer pages** (`finer.rs`). A page that is not on the disk is made from the coarser one: its heights where both have one, a curve between them, and some roughness on steep ground. What lies on an edge depends only on that edge, so neighbours meet. A page whose parent is changed by a brush is written first, or it would change along.
- **Pictures** (`import.rs`, `raster.rs`). `Import` is a `Source` for PNG, raw numbers and TIFF. Pieces of files are read once and at most about 192 MB of them stay in the memory, or one piece if it is larger: a PNG is read as a whole. `cook` writes no level that is finer than the source.
- **In a scene** (`part.rs`). The part "Land" names an index. `ShownLand` is what is shown now, for the picture and the physics, and tells both which sectors a brush has changed.
- **Ways and stamps** (`lay.rs`). A way is a line of points 4 m apart, made even twice and then bound to a slope from both ends, so it cuts hills and fills valleys. It is laid square by square, so its length does not matter. A stamp is a square of heights that count from the mean of its edge.
- **Sectors** are in the same place as the changes of brushes, so land can grow and shrink while it is shown, and undo works for that too.
- **The mode** (`gems/terrain/editor`). A thread writes strokes, so the brush does not wait for the disk.
- **Import from Astra Terrain.** `Export` reads the node Export World of Astra Terrain, set to Godot. Its tiles do not match sectors, so it is resampled. Objects, bridges and houses are not read.
- **Solid land** (`solid.rs`, feature `physics`). `SolidLandGem` gives pages of level 0 a `Shape::Ground` while a body is near: 16 m around it, and as far ahead as it gets in a second. A thread reads them. If a body is about to touch land that is not there yet, the tick reads it itself, so nothing falls through. Pages that nobody needed for ten seconds go away; bodies that sleep are asked too, once in a second. Finding the land below 10,000 moving bodies takes 0.35 ms.
- **Selection.** The CPU lists quarters of pages by distance. Level `l` is used up to 640 × 2^l m, and near that limit its shape turns into that of the next level, and so do its light and colours, which are read from both pages there. Distances use one height of the camera over the ground for the whole picture, so steep land cannot break the order of levels. Skirts hide what is left while pages load.
- **Ridges.** Where a ridge crosses the grid, triangles on the near side have a corner on the far one, and would get its light as a line of dashes. Where the light of a pixel faces the eye much less than its triangle, the land is read up to one height nearer. This costs about 0.1 ms at 2560 × 1440.
- **Streaming.** Two threads read pages, coarse ones first. A frame takes at most eight of them. 1,024 pages, 100 MB, stay on the GPU. A missing or damaged page leaves the coarser one in its place.
- **Where there is no land** the ground is level.
- **Questions.** `Relief` gives heights, and where a ray meets the ground, from the finest page that is loaded.

`cargo bench -p ae-gem-terrain-client --bench flight` flies 150 m over mountains at 1,000 m/s for 15 s, then zooms out to 20 km and back in 3 s each. On the M4 at 2560 × 1440, two runs:

| Part | CPU, median | CPU, longest | Until the GPU is done, median | Longest |
|---|---|---|---|---|
| Flight | 0.86 ms | 2.25 ms | 4.76 ms | 7.44 ms |
| Zoom | 0.65 ms | 1.41 ms | 3.30 ms | 5.26 ms |

No pixel without ground in 1,261 pictures. The first frame takes 26 ms, because the driver finishes its shaders then; it is not in the table. The files had just been written, so they came from memory and not from the disk. The run draws land alone, without a window.

## Vegetation

`gems/vegetation/shared` has the files, the rules and the brushes, `gems/vegetation/client` draws, and `gems/vegetation/editor` is the mode.

- **Two sources.** Plants that somebody painted are in files. Those that grow by rules are in none: a cell and a kind always give the same ones. The brush can take some of these away, which only sets a mark.
- **Files.** `kinds.aplants` has the kinds as JSON. Painted plants lie in beds of 32 m, one packed file for each sector. A plant on land knows no height, so it follows the land; one on an object keeps its height and the way of the surface.
- **Cells.** They are 32 to 256 m long, the longer the further a kind is seen. Two threads find the plants of the cells around the camera, near ones first, and read the models. The renderer gets a whole cell at once (`Scene::add_many`), and no plant is an entity.
- **Edges.** A kind shrinks towards its reach and is gone there. Cells come 12 m before that and go 48 m behind it, so nobody sees one come or go, and a camera that moves to and fro loads nothing again.
- **The brush** asks for every plant what lies below it, land or an object. A stroke is one step to undo, and a thread writes it.
- **Solid plants** (`solid.rs`, feature `physics`). `SolidPlantsGem` puts cylinders on the trunks in the cells of 32 m around bodies, as `SolidLandGem` does with land: a thread finds them a second ahead, and a body that is close to missing ones waits for them.
- **Not there yet:** wind.

`cargo bench -p ae-gem-vegetation-client --bench meadow` drives through ferns and boulders with 20 m/s for 10 s, at 2560 × 1440. On the M4, one run, until the GPU is done:

| Plants around the camera | Median | 99 % below | Longest |
|---|---|---|---|
| None | 4.8 ms | 5.8 ms | 14.5 ms |
| 51,104 | 7.0 ms | 9.7 ms | 13.5 ms |
| 511,225 | 18.5 ms | 21.8 ms | 23.2 ms |

`cargo bench -p ae-gem-vegetation --bench grow`: one core of the M4 grows 13.8 million plants in a second. A touch of a brush of 20 m takes 1.0 ms on land.

`cargo bench -p ae-gem-vegetation --features physics --bench forest`: with 5,000 characters that run outwards, a tick takes 5.3 ms without trees and 6.0 ms among 11,075 solid ones (M4, median of 300).

## Sky and haze

`gems/atmosphere` computes what air does to the light of the sun, after Hillaire (2020). The game moves `Sun::direction`, for example with `sun_direction(hour, latitude, season)`, and everything else follows from it: the colour of the sun, the light of the sky on the ground, the sky itself and the haze in front of distant things. `Atmosphere` sets how much dust there is.

- **On the CPU** (`air.rs`): two small tables, for the light that gets through and for light that is turned aside more than once. They change only with the haze. The colours of `Sun` come from them, when the sun moves. Tests check them without a GPU.
- **On the GPU**, every frame: a picture of the whole sky with 192 × 108 pixels, and haze in a volume of 32 × 32 × 32 between the camera and 128 km.
- **One pass over the picture** draws the sky where the depth is 0, and haze over everything else. No other gem needs to know about it. What is transparent does not write depth and will need haze of its own.
- **Exposure** follows the light, as eyes do, by `Atmosphere::adapt`. A low sun hardly lights flat ground, but clouds and walls fully, so it counts for more than its height says.
- **`Atmosphere::tint`** makes the blue overhead brighter than it is in real air. Light that comes a long way through air gets only a part of it, or the horizon would be too bright and turn green.
- **A `Skybox`** is a picture around the world, from a panorama, a Radiance file (`.hdr`) or six faces. `Behind` puts it outside of the air: stars that show at night and fade at the horizon. `Instead` replaces the computed sky, and then light on the ground and the colour of far things come from the picture too. It is a cube on the GPU with 4 bytes per texel, so 2,048 pixels per side take 134 MB. Files are read without trusting them.

The planet is round for the light and flat for the land. So from 20 km up, one can see where the land ends, though haze hides most of it. There is no moon yet, and stars only with a `Skybox`.

`cargo run --release -p ae-gem-atmosphere-client --example day` shows a day over mountains, and with `--times` how long the GPU needs. On an Apple M4 at 2560 × 1440, on 2026-12-22, five frames each in two runs: computing takes 0.10 to 0.17 ms, and the picture is done 0.3 to 0.6 ms later with sky and haze after the land. With tone mapping the GPU is done after 2.7 to 4.1 ms. On the CPU, a sun that has moved costs 0.05 ms. Other haze costs 33 ms once, so it cannot change in every frame yet.

## Clouds

`gems/clouds` draws clouds with a volume, from the ground, from above and from within. `Clouds` is the weather: one layer with a volume, and `HighClouds` over it, small heaps, a veil or streaks. Veils and streaks are a sheet. Small heaps have a height of their own, so rays go through them and take light from the side of the sun. With `HighClouds::rows` at 1 (cirrocumulus) they stand in uneven rows, as waves in the air make them, steep in front and thin behind. Near 0 (altocumulus) they are soft lumps that run into each other. Both come in wide fields that thin out into open sky. The exposure also looks at the sun 4 km up, or high clouds would turn white when the sun is low. All common types are there by their names, such as `Clouds::STRATOCUMULUS` or `HighClouds::ALTOCUMULUS`; `under` puts one over the other, and `blend` goes from one weather to another. `CloudDrift` is how far the wind has come; a game sends both for the same sky everywhere. `CloudMap` paints clouds at places of a level.

The parts that other gems share:

- **`SunShade`** in `ae-render` is a map of how much sun reaches places below or in something that floats. All surfaces and the haze read it, so clouds make shade on the land and shafts of light. The renderer does not know what fills it.
- **`AirOnGpu`** and `AIR_WGSL` give the light of the sun at any height and the haze in front of anything.
- **`Atmosphere::overcast`** says how much of the sky is hidden. The clouds set it, and the light on the ground and the exposure follow.

Each frame:

1. **Light.** A volume with three levels of 128 × 128 × 32 holds how much cloud there is towards the sun. They go 6.4, 32 and 160 km to each side. Each frame makes one of them, in turns. It leans along the light, so each column is one ray of the sun, and one walk down it is exact for all heights. Its lowest layer becomes the `SunShade`.
2. **Rays.** In `High`, the kept picture has at most 1520 × 855 pixels, because clouds are soft. There is one ray for each 4 × 4 of them, or 3 × 3 up to 720p, through another one in each frame. Steps are long in clear air and short in a cloud, which hides everything behind it after about 100 metres. A sample is at another place within its step in each frame, mostly in the front of a dense one.
3. **Kept picture**, as large as the screen. New rays go into the picture of the last frames, moved to where the clouds are now. How far away they are is decided for each pixel, smoothly between the rays; one distance for a whole cell tears edges in flight. Each cell counts its frames. With a still camera, a pixel becomes the average of 16 rays that are spread evenly over a step, and so it comes to rest. While the camera goes somewhere or the weather changes, it is that of two or three, and what does not look like the new rays is cut, so nothing trails behind. With a still camera nothing is cut: the limits come from the noisy new rays, and would shake the picture. If all rays of a cell differ from it in the same way for some frames, it is dropped. What is left of a cloud keeps its distance, so a thing that comes in front of it covers it at once.
4. **Show.** Over the finished picture, in front of or behind things by their depth.

Without clouds all of this is skipped. Heaps hang down from the bottom of clouds: a noise lifts it by up to a quarter of the layer. Without that, a cloud overhead is one smooth gray area.

What says where a cloud is must be read from the same size of a texture at any distance. The rows of the high heaps once came from a smaller one further away, and heaps wandered when one flew towards them.

The volume of light moves along in whole texels, counted in the clouds. This needs texels that are equally wide: with one map whose texels grew towards the edge, the light of far clouds and their shade on the land jumped every 104 metres of a flight. A test compares pictures from both sides of such a step.

A ray must never run out of steps, or far clouds come and go in flight. With 64 steps they did. With 128, pictures are the same as with 192, and a test looks for lost clouds.

`cargo run --release -p ae-gem-clouds-client --example weather` shows them over a plain, or with `-- --mountains` over mountains. On an Apple M4 on 2026-12-23, the passes of clouds took (the best of three medians, as other programs were running; whole frames with and without clouds differ by about as much when it is quiet):

| ms | 2560 × 1440 | 1920 × 1080 | 1280 × 720 |
| --- | --- | --- | --- |
| Cumulus, `High` | 1.3 | 1.2 | 1.0 |
| Broken clouds, `High` | 1.7 | 1.6 | 1.4 |
| Overcast, `High` | 1.6 | 1.5 | 1.3 |
| Cumulonimbus, `High` | 1.9 | 1.8 | 1.7 |
| Altocumulus, `High` | 1.0 | 0.8 | 0.5 |
| Broken clouds, `Low` | 1.2 | 1.0 | 0.6 |

The goal is 1.0 to 1.5 ms. Storms miss it by up to 0.4 ms, and broken and closed skies at 1440p by up to 0.2 ms. About 0.8 ms of the time at 1440p goes into keeping the picture and laying it over the screen.

What made it two to three times as fast: steps twice as long (the detail of textures must not follow the length of a step, or clouds get blurry), and a kept picture of limited size. Steps that are also longer far away make edges grainy. The first steps in a heap stay short: otherwise rays miss thin clouds in some frames, and holes open and close in them. Averages over a whole picture do not show such things, so look at the worst small part and the worst pixels of it. Where a near cloud moves over a far one, no place on the last picture is right for both, so new rays count for more there. In storms, small bright clouds near the horizon still show a faint pattern of dots.

Things that were tried and did not help: volumes with one or two channels instead of four were slower by about 0.9 ms or more, half the size of the noise and fewer steps gained nothing certain. The finest noise is what costs most, so it is read only where it decides something.

The noise of rays was once visible as grain that boiled, also with a still camera. Three things had caused it: a pixel saw only two places of its step in turns, as the sequence went on by frames and not by rays of this pixel; nothing counted how many rays were in a pixel, so it forgot them; and the cut. While only the wind moves, the last picture is read with the plain filter, as hundreds of sharp ones in a row turn noise into a pattern. `a_still_picture_does_not_boil` measures it.

**Reflections.** `SkyCover` in the atmosphere gem is a picture of what hides the sky, as a level mirror under the camera shows it: seen by an eye as far under the water as the camera is over it. The clouds fill it with the same rays as the screen, but with fixed places and no grain. A picture is one moment and takes 25 frames. The two last ones are moved to where their clouds are now and blended, so nothing jumps. Smaller versions are averages for rough water. `sky_light_below`, `sky_light_below_blurred` and `sky_light_from` read it. On an M4 frames got 0.1 to 0.2 ms longer (2026-12-23, machine not idle).

What is missing: rain that falls and lightning. What is transparent and in a cloud is drawn before or after all of it. The pattern repeats after 131 km.

## Water

`gems/water/shared` has the waves and the height of the water; `gems/water/client` draws them.

- **A list of waves.** The sea is a sum of at most 96 waves out of 256 slots, from 1000 m down to 8 m. A slot has a fixed length, direction and speed; the wind only sets its height, from measured spectra (JONSWAP, and Donelan and Banner for directions). So a storm grows without a jump, and a server only has to send `Sea`.
- **Whole numbers.** A wave fits a whole number of times into 65,536 m and into 3276.8 s. Places and moments are `u32` that wrap around, so the sea is as exact a million kilometres away as in the middle. Sine and cosine are our own, from sums and products, so that shaders can do the same.
- **Heights.** Water also moves to the side, which makes crests sharp. `Waves::surface` searches for the point that has moved to a place, to within 0.5 mm. The movement is limited so that water never folds over itself.
- **Time.** `Moment` comes from a clock that all regions share, never from ticks, which each region counts for itself.
- **In a sector.** Waves of 8 to 64 m repeat in every sector of 1,024 m, so that one picture can hold the slopes of all of them.
- **Shorter waves** are left to the drawing. At 10 m/s, waves below 8 m have 0.6% of the energy of the height, but 72% of the slopes, which are what light shows.

`cargo bench -p ae-gem-water --bench ships` asks for 8 places for each of 200 ships. On an M4 on 2026-12-23 that took 0.55 ms at 10 m/s, with a 99th percentile of 0.59 ms, on one thread. A new wind takes about 0.03 ms.

**The bed.** `Bed` has the depth of the sea from a file of our own that servers and clients share, never from streamed land. A sector has 129 × 129 points, 8 m apart, with four whole numbers: the height, the depth that waves feel, the time to the shore (less than none on land, up to 14 m high) and the way there. All are worked out when cooking, looking one sector around, so sectors agree at their borders. Sectors of deep sea take no space. `Bed::dry()` is a world without a sea.

**Shallow water.** Each wave keeps a part of its height that depends on its length and the depth. The formula has only sums, products, min and max, and a test compares the Rust and the WGSL text word for word. The depth for it changes by at most 0.35 m per metre, which is why waves cannot fold.

**Lakes and rivers** are components. `Bodies` has them in a grid with cells of 32 m, and each cell knows the few lines that can be nearest. They use the waves of the sea, without those that are too long for them. A river comes down to the level of the water it meets before the shore and has no waves there; beyond, the other water rules.

**One question.** `Waters::at` gives the kind of water, its height, normal, current and depth.

**Floating.** `FloatGem` is optional. A hull is up to 64 upright parts. The step is implicit, so 20 ticks per second are enough for a matchbox and a tanker. `Waters::ride` puts ships of other players on the water without any state.

**Drawing.** The pass `waves` computes slopes, and `water` draws after the land and before the sky, so haze and clouds cover it by themselves. It writes depth.

- **Squares.** The sea is cut into squares that stay in their places in the world. Farther ones have fewer points, and points move onto their neighbours before a level changes, as with land. From above, points are closer together. Up to 20 km away the sea is flat like the land, and beyond it goes down to the horizon of the sky.
- **Light from slopes.** Every pixel adds up few things: slopes of waves over 64 m come from the points of the grid, and those of shorter ones from the picture of a sector, 512 × 512 in size. That is computed in each frame, a row and its mirror image together.
- **Fine ripples.** A second picture of 4 m has waves from 56 cm down to 3.5 cm, with its own numbers. Where its texels are larger than pixels, a smooth curve goes through 16 of them. Without both, water close to the eye was blurry and showed the grid of texels. From 134 m up it is not computed.
- **Ripples.** Waves from 8 m down to 0.3 m are slopes too, in a picture of 256 × 256 for 32 m that repeats. A Fourier transform on the GPU adds up tens of thousands of them from the same spectrum. They have no height, so the server does not need them. In the picture, water moves towards the crests, which makes them sharp and the troughs flat.
- **How strong ripples are.** The spectrum gives short waves the same energy in every wind. On real seas they grow with it. What Cox and Munk measured and the spectrum lacks is added to waves shorter than 4 m. Before, it was only roughness, and the sea looked soft, like oil. Gusts leave patches with more and with fewer ripples.
- **From the side.** An eye close to the water does not see the backs of ripples, but a picture of slopes shows them. So the lower the angle, the more of the ripples under a few tens of centimetres are roughness, by their size and not by that of a pixel. That keeps glitter calm.
- **Light out of the water.** More comes out where the eye looks into a wave steeply, where the wave faces the sun, and where water is high. In the shade of clouds the sun has no image on the waves.
- **Repeats.** From far away one could see that a picture repeats. So its waves fade into the roughness with the distance: ripples between 400 m and 1 km.
- **Foam.** Waves push the water together at their crests. Where that is most, it is white now, and where its average over the last seconds is high, foam is left behind. Both are formulas of the moment, so nothing is stored and all players see the same foam. The limits are chosen so that as much of the sea is white as was measured on real seas with that wind (Monahan and O'Muircheartaigh, 1980). `WaterLook::foam_amount` changes it. A picture of threads gives the shape. It also stores how different the threads in a pixel are, so that foam covers as much from far away as from close by. Within 40 m, two finer pictures of the same threads (2.56 m and 0.512 m) add small bubbles, and what a pixel cannot show of them counts as hidden, so foam is as calm as without them. It has heaps with a bright and a dark side, and around and under it bubbles make the water turquoise.
- **What is smaller than a pixel** fades out of the slopes and goes into the roughness, up to what Cox and Munk measured on real seas. So there are no single bright pixels, without help from earlier frames.
- **Sun and sky.** The path of the sun is a formula over all slopes that a pixel can have. What facets send back is worked out for three slopes, and the sky is read once, in their average direction, with its clouds blurred by how rough the water is in a pixel.
- **Into the water.** Two copies, of the colour and the depth of what is already drawn, show what lies in the water. Light gets less on its way by `WaterLook::absorb`, and waves shift what one sees. The pattern of light on the ground (caustics) comes from the ripples; it is computed only when the GPU has seen a shallow place in the picture. The light on the ground is worked out for 1, 2.5, 6 and 15 m; an eye in the water gets a finer picture of it.
- **An eye in the water.** `under water` runs after the clouds. The line where the water cuts the picture comes from the very triangles that are drawn there. Where water flows, only the GPU knows them. It draws those at the eye from above into 16 × 16 heights (`glass.rs`), and cuts the picture along them in the same frame. The CPU gets the heights a few frames later and only decides with them whether to draw the pass. The light that water sends to the eye is a formula (`deep.wgsl`): light of the sun that was turned aside once, and light that was turned aside often. `WaterLook::scatter` and `absorb` say how far one sees. The eye gets used to the depth (`WaterLook::adapt`), beginning at the surface.
- **Shafts of light.** Pushed back along the way of the sun, every look into the water is a straight line on the picture of the caustics, and all lines begin at one point. `shafts.wgsl` adds up the picture along 1536 of them and makes a table for angle, tilt and distance. A pixel reads it once, so there are no steps and no noise.
- **Sand.** Ripples in the sand are a formula of the place, only where the `Bed` has its ground. Set `WaterLook::sand` to 0 if the land's textures have them.
- **Things that float** in the water are a formula of place and time in cubes that repeat. They are never smaller than a pixel, only fainter.
- **From below** (`below.wgsl`) the surface is a window to the sky, and around it a mirror of the lit water and the ground. Foam is a soft cloud. Under water a frame takes 0.25 to 0.9 ms longer than before all this, and above it nothing more (M4, 2560 × 1440, 2026-12-23, busy machine).
- **Surf.** The shared `Surf` and the client shader use 400 numbered waves with a mean period of 8.192 s. The smoothed bed controls travel, slope and direction. A wave grows in shallow water, tips forward and breaks around 0.78 times the depth. The front broadens as water gets shallow. Only energetic waves over deeper water can develop a folded lip. `Waters::at` finds the highest surface of a fold. The shoreward sheet arrives 0.55 s ahead of the crest. Slope and wave size set separate uphill and return times. `Waters::moving` and the renderer weight the currents by sheet thickness. The upper slope drains first, downhill along the bed. Local velocity carries floating foam. Small tongues vary visible film thickness by up to 2.4 cm. Bubbles left on exposed sand fade in place.
- **Water that flows** (`wash.rs`, `wash.wgsl`). In a formula, waves cannot act on each other. So around the camera they are only the source of a simulation of shallow water, which decides what they do on the beach: they break, run up, drain through the sand and slow down the next one. There are two squares of 512 × 512 cells. The small one has cells of 25 cm and is 128 m wide. The wide one has cells of 1 m, is 512 m wide and gives the small one its water, foam and wet sand. So the water ahead of a camera that moves has flowed for a while already, and only gets finer. With the small square alone, its border could be seen 64 m ahead: waves, foam and the edge of the water did not meet there. Both stand still in the world and wrap around. A step is that of Stelling and Duinmeijer (2003). The formula leads the wide square at its border and where it is deep, and there each block of cells takes its turn in one of four frames. Around 200 m away the formula takes over, over 78 m. Its foam begins as early as that of the simulation, so that both look alike. **It is for the eye alone.** `Waters::at`, servers and what floats keep the formula, and in the surf the two are 21 cm apart in half of all moments and more than 1 m in one of twenty. So the formula also leads the water around the 8 closest entities with a `Hull` or a `Wake`: there it is under 1 cm and 5 cm (`boats_fit_into_the_water`). It begins again when the ground or the level changes and runs for a second before it is shown. Each square stops where no shore is in it. The small one also does over 65 m up, and the wide one over 300 m. `WaterLook::flows` turns it off.
- **Points for water that flows** are 25 cm apart up to 16 m from the eye, if that is lower than 8 m. They get the average height of the water around them, or a front that is narrower than their distance would look like a saw. Pixels read the slopes of the simulation itself. Through a long lens, fronts 50 m away still show steps.
- **Shore contact.** `Bed::fit_shore` accepts optional 2 m ground triangles for both client and server. The island example supplies these from the cooked terrain. Nine GPU texture layers hold tiles around the eye. The original 8 m grid still works alone. `Bed::shelter` protects harbours and river mouths. The example passes `Surf::climbs` to the terrain’s `WetGround` to darken the sand.
- **Shore spray.** Drops fly where the simulation closes in on itself in shallow water: where a wave meets the water that runs back, or a wall. They start with the speed of the front, which follows from no water getting lost. The GPU keeps the last 4,096 of these places and draws those up to 30 m away in one indirect draw after the clouds. Breaking crests farther out throw none, because of a patent (see the decision log). Without the simulation, the grid estimates impacts from the formula. `WaterLook::spray` ranges from 0 (off) to 2 and defaults to 1. The [shore study](shoreline.md) covers the measurements and limits.
- **What surf costs.** Squares of the sea have four kinds of pipelines: only the small square of the simulation, both squares, simulation and formula, and neither for deep water. Code that does not run costs time too: 0.7 ms on the open sea and 2.1 ms on the beach before they were split. Squares that are all under land are left out. The simulation takes 0.8 ms per frame, 0.3 ms of them for the wide square. A whole frame on the beach takes 10.5 to 10.9 ms at eye height and 9.9 to 10.1 ms from above, which is 0.3 to 0.7 ms more than with the small square alone (measured in turns, `film --times`). On the CPU, 1,600 questions in the surf take 4.7 ms and not 0.8 ms (`ships`).
- **Lakes and rivers.** `lakes.rs` puts their triangles on the GPU once, in pieces of 256 m of which only those in the picture are drawn. Large lakes are cut up on a thread. The same shader as for the sea draws them. The pattern on a river goes with the current: two of them take turns, each for 2 s. The current is not the same everywhere, so with longer turns the pattern is stretched into rings. Rapids are white. `OwnLook` gives one water its own colours.
- **Boats.** `Wake` leaves waves and foam behind a boat, in two pictures around the camera that are drawn anew in each frame. `KeepsWaterOut` keeps the sea out of an open hull.
- **Lamps** shine on waves with the same formula as the sun, in water and in foam.
- **Level ground.** Where there is no land, terrain draws a floor at `Scale::empty`. Set that far under the sea before cooking, or both are at the same height.

On an M4 at 1440p on 2026-12-23, whole frames took (lower sixteenth of 80 frames, the best of three runs, machine not idle):

| ms | without water | with water |
| --- | --- | --- |
| Open sea, 6 m high, low sun | 2.3 | 4.9 |
| Open sea, 150 m high | 2.1 | 4.9 |
| Open sea, 1.8 m high | 2.1 | 4.5 |
| Lake in the hills, 2 m over it | 3.2 | 6.5 |
| Beach, 8 m high | 3.3 | 6.9 |

So the open sea costs 2.5 to 2.8 ms, and shores and lakes up to 3.6 ms. **The goal was 1.5 ms, and it is not met.** No single part is to blame. Without its shading the sea still takes 1.1 ms: slopes, points and copies. The sky costs about 0.2 ms, foam 0.2 to 0.5 ms, and what lies in the water 0.15 ms. What helped: one reading of the sky and not three, 4 and not 8 samples along a stretched pixel (which was also closer to the truth), and points a little further apart. Points further apart than 1/52 of their distance leave cracks between levels at some heights; a test looks at 4,000 of them.

With water that flows, on 2026-12-24, on the same M4 at 1440p (`film --times --view …`, wind 7 m/s, median of 200 frames, the middle of three runs, machine not idle):

| ms | without water | with water | 99 % are below |
| --- | --- | --- | --- |
| `eye`: beach, 1.7 m high | 3.8 | 10.9 | 12.0 |
| `above`: beach, 9 m high, looking down | 3.3 | 10.1 | 11.7 |
| `open`: open sea, 6 m high | 3.0 | 6.4 | 6.7 |

So water takes 7.1 ms on the beach and 3.4 ms on the open sea of this island. Before the pipelines were split it was up to 7.8 and 4.8 ms. **The goals of 1.5 ms for the sea and 0.4 ms for surf are still not met**, but 99 % of whole frames stay within 12 ms, on the beach only just. An M1 Pro has not been measured. What is left on the beach is mostly foam and the look through the water, which cover most of the picture there.

Tests compare each pixel with the average of 16 finer ones, still and moving. From one frame to the next, the worst square of 16 × 16 pixels of a picture with 480 × 270 changes by up to 12 of 255 other than it should, and by up to 26 in the glitter of a low sun, which really changes by 100 there. On a river it is 11. Other tests look for holes from 12 m to 20 km, for the same picture a million kilometres away, and whether something that floats at the height from `Waves::surface` is on the drawn water.

## Live effects

The [vfx gem](vfx.md) has 1,024 playback slots per region, including a primary slot. `ae-gem-vfx` holds requests and generation-checked handles. `ae-gem-vfx-client` checks live assets at load time and uses the device and queue of the scene. In RenderSet::Prepare it removes off-screen requests with known bounds from the batch, advances the rest and publishes the last draw list under a shared budget. A sleeping request stays in Playback. The solver rebuilds its live interval on return. Each nonempty type has one dispatch per step. All types share one draw per layer. The vfx pass reads reversed scene depth after water and sky. When a cloud layer casts shade, two draws split the light across the cloud pass. Both finish before the underwater pass and tone mapping. The server can use the request without a renderer. The optional network feature registers one start component on both sides before protocol negotiation. The server owns its lifetime and limits starts per player. Replication handles interest and reliable entry and exit. Clients bind each replicated entity to a playback generation and use its server tick and seed. Only stationary origins with fixed inputs cross the network. No cosmetic state persists.

Playback owns optional checked parameters and entity sockets. The client records relative poses in FixedLast for world births and moving ground contact. Local drawing follows Smooth. The terrain gem supplies level-zero pages at startup. The client checks their seams, converts heights to metres and passes an immutable grid to the shared solver. The solver has no dependency on sectors, entities, terrain files or engine code.

## Picking

`Picker` gives the ray through a pixel and the first entity on it. It uses the places that the last frame showed, tests the spheres of all instances and then the triangles of those that the ray meets. A test draws 124 boxes and compares every pixel with the picker. In the bench of the scene it takes 0.33 ms with 100,000 instances, which is fine for a few rays per frame. Rules on a server have no such question yet; they need a spatial index in `ae-world`.

## Physics

`gems/physics/shared` moves bodies, and brings them into scenes, the editor and scripts, also on a server.

- **Rapier is inside.** It finds and solves contacts. Nothing of it is public: `Body`, `Collider`, `Velocity`, `Pushes` and the resource `Physics` are our own. So it can be replaced, and its version is not part of our interface.
- **The shape of a model** is read by the gem itself (`triangles.rs`), without its pictures, so a server and a client collide with the same triangles. A test compares them with those that the renderer draws from near.
- **Only what changed goes in, and only what is awake comes out.** Change detection finds bodies and colliders that somebody has changed. After the tick, places are written for the bodies that Rapier has awake. A place that differs from the last one that was written was set by the game: a free body is put there, and one that moves by rules goes there within the tick and pushes what is in its way.
- **Steps.** A tick is divided into steps of at most 1/60 s.
- **Far away.** Rapier counts in `f32` from an origin, which is the middle of a sector. It follows the awake bodies in whole sectors, so a result a million kilometres away is the same to the last bit. Things in one `App` should be within some 10 km of each other.
- **Colliders of children.** `PartOf` says to which body a collider belongs. The client finds the nearest object above with a `Body`. A free body does not follow the object above it (`Loose` in `ae-scene`).
- **Shapes.** A collider is `Like the shape` by default: exact for the forms of the engine, and the triangles of a model. A free body cannot have triangles, as they have no inside, and gets their hull. Hulls and triangles are prepared once for all that share them.
- **Characters.** `Character` is our own code on top of the shapes and casts of Rapier. Each tick it goes out of what it is in, slides along what is in its way (up to four things), tries a step up at a low obstacle, and looks for the ground below. What it stands on takes it along at the end, because everything is still where it was. It is a body that moves by rules, so nothing pushes it; it pushes free bodies with a limited force. It looks for its neighbours once in a tick, and other characters are upright posts to it, so meeting one is a bit of arithmetic. That made a crowd four times cheaper than asking the physics world each time. All characters walk at the same time on all cores and see each other where they were after the last tick; two that overlap both go half of the way out.
- **Triangles near a character** (`facet.rs`). Once in a tick it takes those of land and meshes out of their trees, up to 48. For most of them the plane decides, which is a few products, and only edges and corners need a real cast. On hills this made 5,000 characters take 5.0 ms instead of 13.4 ms. If there are more triangles, the whole thing is searched as before.
- **Joints.** `Joint` is on the body, or on something that is `PartOf` it, so a body can have many. Its ends are where the two are when it is made, and stay when only a motor, a range or a length changes. What has no body is held by one fixed body that stands for the world and moves along with the origin. A joint waits for its body and comes loose when what holds it goes away. `tear` compares the impulses of the last part of a step with `strength`.
- **Order in a tick.** Scripts, what scenes describe, `Simulate`, children follow, `Reactions`. In `Simulate`: changes go in, bodies are joined, characters walk, time passes, joints break.

Measured on an M4 on 2026-12-24, in ticks of 1/60 s, with bodies that all run to one point and push each other:

| Awake bodies | Median | 99th percentile |
|---|---|---|
| 1,000 | 0.9 ms | 1.2 ms |
| 5,000 | 2.5 ms | 3.2 ms |
| 10,000 | 4.6 ms | 5.3 ms |

With characters instead of bodies, 1,000 take 0.8 ms, 5,000 take 4.6 ms and 10,000 take 8.8 ms. A thousand chains of ten links that swing take 3.3 ms.

About a tenth of the time of bodies is ours and the rest Rapier. One core needs 10.9 ms for the last row, so it uses all of them (`parallel`), and eight contacts at a time (`simd8`). Run `cargo bench -p ae-gem-physics`; `cargo bench -p ae-gem-physics` is the same with a script on each. 1,000 bodies that sleep cost 0.005 ms, and a ray into them 0.2 µs. The scene `horde` of the editor's example shows 5,000 monsters with scripts.

What is missing: ropes that are drawn as ropes, and vehicles.

## Navigation

`gems/navigation/shared` lets characters find ways and scripts send them, also on a server. It uses only the public questions of `Physics`.

- **Ground** (`tile.rs`). A tile has 32 × 32 cells, of 0.5 m for people and up to 2 m for giants. For each cell, rays look for floors from the top down, and a capsule of the size of the character tests whether it has room there. If the middle has none, a place a third of a cell aside may, which finds doors that are hardly wider than the character. Two cells are linked if a step or a slope leads from one to the other. So the ground is exactly what characters collide with, and no triangles have to be read. Each size of character has tiles of its own, made when somebody comes there: one for each core in a tick.
- **Gates.** Up to 8 cells at the edge of a tile that lead to the next one are a gate. A tile knows how far it is from each of its gates to each other.
- **One search for a goal** (`goal.rs`). It runs from the goal to whoever asks, from gate to gate, always to the most promising one. When the next one asks, it turns to them and goes on; what it has settled stays right. Each cell of the tiles where somebody walks then has an arrow, so a walker only looks up where it stands.
- **Rough goals.** A fixed place has its own search. Those who hunt the same entity share one for the square that it is in, and from far away the square is larger. A test with mazes found that sharing between different places that are only near each other lets walkers go back and forth for ever, as a wall can be between them.
- **Walking** (`walk.rs`). Every 12 ticks a walker follows the arrows for up to 32 cells and goes straight to the furthest that it can see on the grid. If it sees the goal itself, it needs no search.
- **Each other** (`steer.rs`). In each tick a walker looks at up to 10 neighbours, and if it would meet one within 1.2 s it takes the best of eight other directions, or waits. Two streams that both wait would do so for ever, so after a second a walker pushes more and keeps to its right, and then to its left.
- **A full place.** Not everybody has room at the same place, so whoever touches one who has arrived has arrived too. That holds only within the circle that so many people fill, or after three tries in vain. Without that limit it spread along the queue, 18 m back to a corner, which was then blocked for good. Two crowds of 100 that pass each other at the end of a wall are all there after 31 to 39 s, in 40 of 40 runs.
- **Changes** (`watch.rs`). When a collider that is not free comes, goes, or lies still again after it moved, the tiles around it and the searches across them are forgotten.

Measured with `cargo bench -p ae-gem-navigation` on an M4 on 2026-12-24, in ticks of 1/60 s, in a town of 400 houses and yards:

| Walkers | All after one, median and 99th percentile | Each to its own place | Longest in the first second |
|---|---|---|---|
| 1,000 | 0.36 and 2.0 ms | 0.30 and 0.5 ms | 6.8 ms |
| 5,000 | 1.2 and 2.1 ms | 1.2 and 3.2 ms | 9.5 ms |
| 10,000 | 2.3 and 3.2 ms | 2.6 and 6.0 ms | 12.1 ms |

With physics, 10,000 take 9.9 ms. The work of new questions is spread over ticks: without that, one tick took 111 ms when 10,000 asked at once. Now they wait instead: 5 s after such a start, their mean speed was 2.0 of 3.5 m/s.

- **Passages** (`mark.rs`, `cross.rs`). A jump, a ladder, a door or a lift is a gate at each of its ends, so the search knows it like any other and costs nothing where there is none. Arrows from 8 on lead into a passage, and then `cross.rs` leads the walker. A jump is thrown with the exact speed that reaches the other side. Whoever has their turn slips past the others (`Walk::slip`), and only the nearest one goes to a ladder: with 20 in both directions, those who waited at its foot kept the others from coming down.
- **Areas.** Each floor has a cost for a metre, and closed ones are left out. The shortest straight line counts only as long as it does not lead into something worse. What a `Traveller` cannot do is part of its size, so those who climb and those who do not have tiles of their own.
- **Around** (`around.rs`). All places that somebody can walk to within some metres, with how far that is. Fleeing, wandering and keeping a distance (`habit.rs`) choose among them.

With habits (`cargo bench -p ae-gem-navigation --bench habits`, the same machine, whole ticks with physics, median and 99th percentile), 10,000 take 9.7 and 18.7 ms on patrol, 9.1 and 24.6 ms when they wander, 11.8 ms when they keep a distance, and 13.5 and 18.7 ms when all flee. Other work ran on the machine at the time.

- **Found jumps** (`leap.rs`). For a `Traveller` who jumps or drops, a tile also looks from its edges for ground across a gap, further up or further down, and tests the whole flight with the shape of the character. What it finds is a passage without an entity. Measuring a tile takes about 0.3 ms longer, and walking costs the same.

What is missing: ways across land that physics has not loaded, and water.

## Behaviour

`gems/ai/shared` lets characters notice, decide and work together, also on a server. It asks `Physics` and `Paths` only what everybody may ask. States are in `ae-script`, as every script can use them.

- **States** (`ae-script/src/state.rs`). `states!` makes a kind of states that can be in each other. A script says what happens on entering, during and on leaving.
- **Notes** (`ae-script/src/note.rs`). Scripts write down what they do for entities that somebody watches. For all others it costs a look into a short list.
- **Senses** (`sense.rs`). Everybody looks every 0.1 s, not all in the same tick. Those of the other sides are found by their square, and a ray tests only the most important ones.
- **Plans** (`plans.rs`). A tree is made once for each kind of script and shared. Each one only keeps where it is in it.
- **Squads** (`squad.rs`). Scripts put what they want on themselves, and before the next scripts a system decides for the whole squad: whose turn it is, who stands where around somebody, and which place in the formation. So a crowd can ask in parallel, and gets the answer a tick later.
- **Places** (`tactics.rs`). Cover and places to shoot from are chosen among what `Paths::around` gives, one for each metre, by how far they are, and tested with rays to both shoulders. It looks 6 m far first and 14 m only if that finds nothing, which made the search four times cheaper.

Measured on an M4 on 2026-12-24, 10,000 each: hunting one 0.3 ms and two armies that see each other 1.3 ms (`--bench senses`), plans 0.5 ms as a crowd (`--bench plans`). Whole ticks with physics, in squads of eight (`--bench tactics`): shooting and hiding 10.0 and 14.0 ms (99th percentile), surrounding 15.4 and 21.8 ms, in formation 11.3 and 17.0 ms. Other work ran on the machine during the last two.

Complete guards who do all of it (`--bench guards`) take 10.8 and 14.5 ms for 10,000, and 1.4 and 2.7 ms for 1,000.

- **What they think** (`aloud.rs`, here and in the navigation gem). The editor puts what is selected into `Notes`, and gems write and draw what they know about those. So the editor knows no gem, and a game without `Notes` spends nothing on it.

- **Low cover** (`tactics.rs`). A place also counts as cover if it hides somebody who crouches. `Character` can get lower, and stands up only where it has room. A wall must be higher than the crouched head, by some 15 cm for an enemy 10 m away, or only a narrow strip behind it is hidden.
- **Danger** (`danger.rs`). All dangers are in one list for a tick. Senses notice them like anything else, and nobody chooses a place within their reach.
- **Director** (`director.rs`). It only counts and decides how many enemies there should be; scripts make them. `Stress` is counted from the `Memory` of the enemies every 12 ticks. Four players and a director add less than 0.1 ms to a tick with 10,000 enemies (`--bench director`, M4, 2026-12-24).

With crouching and danger, the guards of `--bench guards` take 11.6 and 16.0 ms for 10,000, and 1.6 and 3.0 ms for 1,000, while other work ran on the machine.

## Strategic camera

`gems/strategic-camera` is the first gem with only a client side. Its camera has a pose: a focus on the ground, a distance and a direction. Input changes the goal, and what is shown moves towards it at a speed that does not depend on the frame rate. Zooming and dragging keep the ground under the pointer. It looks down more steeply from higher up. `follow_ground` keeps the focus on terrain and the camera above it. Between two frames the ground counts as level at the height of the focus, so on steep land dragging is close but not exact.

## Scene

`Scene` describes what there is to draw: meshes, materials and instances. It lives on the CPU, exists before there is a device and records what has changed. `SceneBuffers` keeps the GPU's copy. Entities with a `MeshInstance` and a `Transform` are carried over to it in `RenderSet::Prepare`, by change detection.

Each frame:

1. **Update.** Changed instances are collected, each once, sent in one piece and put in their slots by a compute shader. If more than half changed, all are sent. Nothing is sent when nothing changed.
2. **Cull.** A compute shader tests the bounding sphere of every instance against the view, and appends the visible ones to a list. Each primitive of a mesh has its own range of that list, with room for all instances of the mesh.
3. **Draw.** One indirect draw per primitive. The number of draw calls depends on the meshes and not on the instances.

Things to know before changing it:

- **The vertex shader gets the instance from a vertex buffer, never from `instance_index`.** On Direct3D 12 that value includes the first instance of an indirect draw only while wgpu's indirect validation is on. This was read in the source of wgpu 31.0.1.
- An instance is 64 bytes: three matrix rows, the mesh, flags, and the sector, and a reserved word for material changes.
- Places are made relative to the camera in the shader, translation first. Depth is reversed, 1 close by and 0 at infinity.
- **Detail.** `add_mesh` makes up to four versions with fewer triangles of each mesh that has at least 400, in `detail.rs`. All of them share its corners, so bones and textures stay right. The culling shader takes the one with the fewest triangles whose error is below 0.4 pixels. That needs no work from whoever makes a model. The mannequin has 13,743 triangles, then 4,535, 1,497, 492 and 162, and making them takes 39 ms on an M4 when the model is loaded. The asset pipeline will do it once and keep them.
- **LODs of a file.** A model that brings versions with fewer triangles keeps them, and none are made. They are known by the extension `MSFT_lod`, or by names that have `_LOD0`, `_LOD1` and so on. At most four are used besides the first; of more, the last one stays. `Detail` chooses: `Auto`, `Own`, `Made`, `Regolith` or `Full`. How far off each one is gets measured from 1,000 points of the surface, so that the culling shader treats all alike. Cards with a picture of a tree are far from its leaves, so every level is used at the latest when the model is `8 × √triangles` pixels large, between 50 and 800.
- **Regolith meshes** have no levels. `cells.rs` gets them ready, `regolith.wgsl` goes down the tree of cells and puts corners in place in a pass between culling and drawing, and one indirect draw shows all of them. How and why is in [geometry without levels](geometry.md). If there is no room for what was chosen, the same frame chooses again and coarser, up to four times, so nothing is missing. The buffers and the allowed error adapt over the next frames; who only draws when something changes has to go on until `RegolithStats::is_settled`. `Model::kept_in` names a file for what was made ready. `ae-scene-client` puts it into `.astra/meshes` of the project, and it is made again when the model is another one.
- Culling is by view only. Hidden objects are still drawn. Slots are stable, so that culling against the depth of earlier frames can be added.
- Matrices that mirror are not supported yet.
- **Kinds of materials.** A `Kind` is WGSL with a function `surface`, which the engine puts between its own corner and light code (`kinds.rs`). A material has a kind and its own words in one buffer, and only words that change are sent. `Scene::dress` gives a mesh other materials without copying a triangle. Draws are sorted by kind, one indirect call draws each kind, and a list tells culling which draw belongs to which part of a mesh. Pipelines are made on a thread of their own; until one is ready, the last one that worked is drawn, or the plain one. A mistake is told by `Kinds::mistake` and leaves the picture as it is.
- **Regolith and kinds.** A cell can have triangles of several kinds, so `sort.wgsl` sorts the triangles that are seen: it counts each kind, adds up, and spreads them, with a draw for each. With one kind in the scene this is left out.
- **What kinds cost** (`cargo bench -p ae-render --bench kinds`, Apple M4, 2560 × 1440, 2026-12-24): 10,000 boxes with 1,000 materials take 0.15 ms on the CPU and 0.3 ms to draw, with one kind as with 16. 1,024 boulders as Regolith meshes take 0.5 ms more on the GPU with 16 kinds than with one.
- All textures are in one table of 1,024 places, bound once, and a material names its place. White fills the empty places, because Metal does not allow empty ones. The table has a bind group of its own, because wgpu does not allow one next to a uniform buffer. This needs `TEXTURE_BINDING_ARRAY` and non-uniform indexing; a device without them is refused.
- Smaller versions of textures are made on the CPU when a texture is added, averaging light and not sRGB numbers. The asset pipeline takes this over later.
- Light comes from the sun, from lamps (see [Lamps](#lamps)), and the same ambient light from everywhere. Opacity has no effect yet.
- Rules move things 20 times a second. An entity with `Smooth` is drawn between its places in the last two ticks, so up to one tick late. Inserting a new `Smooth` makes it jump. It works for cameras too.
- `Model::read` reads glTF 2.0. All nodes of a file become one mesh with a primitive per material, so a copy of a model is one instance. Mirrored nodes are turned the right way round, and missing normals are made flat. Normal maps, holes (`MASK`) and see-through materials (`BLEND`) are read; light that surfaces give off and vertex colours are not yet. The asset pipeline takes this over later.
- WGSL has no imports. A crate shares WGSL as a `Wgsl` constant, such as `SCENE_WGSL`, and `Gpu::shader` joins the parts it is given. Mistakes are reported with the file and line, which wgpu's own message does not have.

`crates/astra-engine-client/tests/window.rs` opens a real window and counts the frames it shows. It runs only with `AE_REQUIRE_WINDOW=1`, which CI sets on all three systems; Linux uses a virtual screen there.

`crates/ae-render/tests/scene.rs` proves it with 100,000 instances: the GPU counts the same ones as the CPU, and each visible one reaches the picture. Measured with `cargo bench -p ae-render` on an Apple M4 on 2026-12-22, boxes of 12 triangles at 2560 × 1440, medians:

| Instances | Visible | Moving | CPU | GPU done after | Sent per frame |
|---|---|---|---|---|---|
| 10,000 | 8,014 | 250 | 0.11 ms | 0.63 ms | 17 KB |
| 100,000 | 83,888 | 0 | 0.18 ms | 1.75 ms | 0 |
| 100,000 | 83,888 | 2,500 | 0.30 ms | 1.78 ms | 170 KB |
| 200,000 | 168,442 | 5,000 | 0.49 ms | 2.94 ms | 340 KB |

Before sectors the CPU took 0.13 ms, 0.21 ms and 0.33 ms in the last three rows.

Real models have many more triangles, so this says little about the `overland` target.

## Lamps

Entities with a `PointLight` or a `SpotLight` light all surfaces around them. There can be thousands in the world, and up to 512 in one picture.

1. **Collect.** Change detection keeps a packed list of all lamps. A lamp with `Smooth` moves between ticks like a mesh.
2. **Choose.** The CPU tests each lamp against the view. If more than 512 are left, those that matter least are left out. The next ones are darker, so none comes or goes at once. If all matter alike, as in a city seen from high up, a fixed luck of each entity decides, or all would be nearly dark.
3. **Assign.** The picture has 48 × 27 parts, and the distance from the nearest to the farthest lamp has 128 slabs. For each part and each slab there are bits for the lamps that may reach into it. A pixel takes the lamps that are in both. One more word for each says which of its words are not 0.

Things to know before changing it:

- Parts and slabs only leave out lamps that do not reach a place, so the picture never shows where one ends. A test compares with adding up all lamps.
- Nothing depends on earlier frames, and nothing waits for the GPU.
- Light that is smaller than a pixel is spread to its size and gets darker by as much, and is stretched where a surface is seen from the side. The edges of cones too. Without this, lamps far away flicker.
- `strength` is the brightness of a white surface that faces the lamp at 1 m, in the unit of `Sun::color`. Nights in games are much brighter than real ones, so it is not converted from lumens.
- The light ends at `range` and is exactly 0 there.
- Lamps are always bind group 3. A pass makes two pipelines from one shader, with `LIGHTS_WGSL` or with `NO_LIGHTS_WGSL`, and uses the second one while `LocalLights::count()` is 0. So a world without lamps pays nothing.
- **Lamps shine through walls for now.** A factor for shadows will go into `reflect_light` and `light_here`, and its data into group 3, so users do not change.

Measured with `cargo bench -p ae-render --bench lights` on an Apple M4 on 2026-12-23 at 2560 × 1440, on a busy computer: about 260 to 310 lamps in view cost 0.45 to 0.9 ms on the GPU and 0.06 to 0.3 ms on the CPU. Not measured on desktop GPUs yet. `cargo run --release -p astra-engine-client --example harbour` shows them.

## Editor and Astra

`ae-editor` depends on [Astra](https://github.com/astra-3d/astra-gui) by git, on its main branch, as Astra Terrain does. `Cargo.lock` holds the commit and `cargo update -p astra` moves it. Both projects must use the same `wgpu`, now 31.0.1, because they will share a device; a CI job builds the editor against the newest Astra to find a mismatch early.

They do share it: the window asks Astra for the GPU features of the engine (`Gpu::FEATURES`), `Gpu::shared` takes its device, and the engine's picture is copied into the panel.

**Scenes.** `ae-scene` owns the `.ascene` file, which is JSON text. A scene is a list of objects with a name, a place, a parent and parts. A part is a kind (`shape`, `light`, `sun`, `camera`, or one of a gem) with its settings; only settings that differ from their default are written, and a part of an unknown kind is kept as it is. `App::add_part` tells the engine about a new kind: its properties and the components that they become. The editor makes its fields from the same properties, so a gem writes no interface. `along_with` lets the editor add a part together with others, and `outlined` gives it lines to draw around a selected object. `SceneFileGem` shows a file in a game. While a game runs, entities have no parents: every object gets its place in the world. `Child` remembers the parent and its place there, and children follow it in `FixedUpdate` and `Update`. `family::spawn` makes another of an object with everything below it, also of one that is switched off, and `family::despawn` removes both.

**Two worlds.** The editor's `Stage` has one `App` that shows the scene as it is edited and runs nothing but drawing. Play makes a second one with the whole game, from the function that `Project` holds, and throws it away afterwards. So a game cannot damage a scene. A game that panics is stopped, and what it said is in the console. Changes made while it runs go to both, and stay.

**Patterns.** An object with a file of its own is an `.aobject`, a scene with one object at its top. A scene holds only a link to it (`Object::pattern`), and parts with what is different. `Patterns` reads the files once and fills links in when a scene is shown, so everything after that, such as `Shown::file`, sees ordinary objects. `Shown::source` is the scene with its links, and `Shown::origin` says to which link an object belongs. Objects from a pattern get numbers in the upper half, made from those of the link and of the object in its file. They are the same every time, so entities stay when a file changes. A thing that a game makes with `spawn_pattern` finds only objects that were made with it, never one of the scene with the same number.

**Scripts.** `ae-script` gives single objects behaviour in ordinary Rust. A type made with `script!` has fields that the inspector shows, and `impl Script` has the times: `start`, `update` every frame, `fixed_update` every tick, `on_destroy`, and four for what the object touches, such as `on_collision_enter`. A gem that notices touches fills `Meetings`, and scripts hear of them in the set `Reactions`, after everything has moved. `App::add_script` makes it a part like any other, named after its type. `Me` is the way to its object and the world. All scripts of one type run in one system that has the world for itself, so they do not run at the same time as each other. 5,000 of them are fine; for much work in each of very many things, write a system. A script that panics stops the game with its name and that of the object in the console.

**From a saved file to the window.** `Project::scripts(ae_editor::source!())` turns this on. `code.rs` writes `scripts/mod.rs`, which adds every script to the game. `build.rs` watches the code and runs cargo in the background, and what the compiler says goes to the console, where a double click opens the line. `code::programs` finds the programs for code on the computer, on a Mac every relative of Visual Studio Code by its `product.json`, and Edit, Open scripts with, chooses one. There is no patching and no loading of libraries, which would need unsafe code: the program starts again with its state. `relay.rs` does it. The process that is started has no window and starts the editor as its child. When a new program is ready, nothing is played and the window has the focus, the editor writes its scene, history, selection and view into a file, and the first process starts the new program with it. The old window closes only when the new one is there. If the new program ends before, does not build its game, or takes longer than half a minute, the old one goes on and says so. A small change takes about two seconds on an M4. On Windows the new program is built into a folder of its own, because one that runs cannot be replaced; this has not been tried on a real machine.

**The window.** The look is that of Astra VFX: palette, fonts, icons. The arrangement follows Unity: hierarchy, scene and game, inspector, and below them project, console and gems. Panels are tabs that can be dragged anywhere, and `dock.rs` has four arrangements to begin with. `Document` holds everything that panels share, as signals, and every change goes through it, which is where undo is.

**Panels of gems.** A project adds one with `Project::panel`, usually from the `-editor` crate of a gem. A `Panel` has a name, an icon, the endings of the files that it opens, and a function that makes its content. That gets a `Desk`: the open file, the files of the project, the selected object, its settings, and the world of the game that runs. `Preview` is a small game of its own in a panel, made with the gems of the project; it starts when somebody sees it and stands still while nobody does. `ae_editor::kit` has the colours, icons and controls, so that such a panel looks like the others. A layout that names a panel whose gem is gone loses only that tab. `read_window` clicks through the window without a GPU, for tests.

**Limits.** A gem that needs `MainWindow` does not work inside the editor yet. Games get keys by the letter that was typed and not by the place of the key, so on other keyboard layouts WASD can be elsewhere.

## Scripts

- **On a server.** Scenes and scripts know components as data and never who draws them. `ae-scene` gives an object with a shape its `Form`, and `ae-scene-client` adds the mesh. A server has no frames, so `start`, `fixed_update`, `crowd_update`, touches, timers and messages run there, and `update` does not. `gems/navigation/shared/tests/server.rs` lets a hunter run round a wall with nothing of a window in the program.
- **Calling.** A script is taken out of its entity while it runs, so it can have the whole world. What would pull the ground from under it, such as destroying its object, happens when it returns; opening a scene happens once all have run.
- **Times that a script does not have.** The empty functions of the trait say that they are empty, and that kind is not asked again. 10,000 scripts without an `update` cost 0.01 ms in a frame.
- **What scripts are told** (`event.rs`). One system in a frame finds out what happened, and each kind takes what is for its objects. Others only bring facts: physics fills `Pointed`, `Touching` and `Bumps`, the renderer answers `Watched`, `put_in` notes `Regrouped`, and `App::run` runs the schedule `Leave` at the end. A kind without a function for an event says so once and is not asked again, and then nobody looks any more whether its objects are in the picture. `Touching` remembers to which objects two colliders belonged when they met, as one that is gone cannot tell. On an M4 on 2026-12-24, 10,000 scripts that are told in each tick what they still touch take 0.60 ms.
- **Scripts that rest.** `Live` knows whether a script rests, and the systems for updates pass over it. Everything else still calls it. `set_running` is a wish like `turn_off`, so nothing changes under a script that runs. `turn_off` removes the script.
- **Lines in a scene that is edited.** `sketch_still` clears `Sketch` and calls `on_sketch` of all scripts, also of those that never started. The editor does it when it paints the scene, so a scene that stands still costs nothing. The function has `&self` and `&Me`, so it cannot change what is edited. `Sketch::selected` says what is selected.
- **Timers** (`timer.rs`) are in one heap by tick, so waiting is free. They belong to one script, not only to its entity: each has a number, and one that was turned off and on is another. 10,000 that ring ten times in a second take 0.9 ms in a tick.
- **Steps** (`steps.rs`). A block is polled only when its wait is over, so 10,000 that sleep cost nothing. `until` keeps the question and does not poll the block until it is true. On an M4 on 2026-12-25, 10,000 steps that act ten times in a second take 2.1 ms in a tick (timers: 0.9 ms), and 10,000 that ask in every tick 0.7 ms.
- **Saved games** (`ae-scene/session.rs`, `ae-script/games.rs`). When no script runs, every object is compared with the scene and what differs goes into a `Session`; another thread makes the text and writes it. The first line of a file is only what a list shows. On an M4 on 2026-12-25 (`cargo bench -p ae-script --bench games`): 10,000 changed objects among 20,000 stop the game for 6.9 ms to save and 39 ms to load, 1,000 among 51,000 for 13 ms and 80 ms.
- **Messages** (`message.rs`) wait until all scripts have run. Answers come the next time, so two that answer each other cannot stop the game. 10,000 in a tick take 1.0 ms.
- **Settings that look after themselves** (`edit.rs`). `PartKind::looked_after` holds a function for changes in the editor, and every script has one. After each change `Document` finds the parts that differ, and `PartKinds::look_after` gives back what else to set. That goes into the same step of the history. It runs once and not again for its own changes, so two scripts cannot go on forever. Undo and redo do not call it. A script that panics there is reported, and the change stays without it.
- **Parts while playing.** `ae_scene::set` changes a setting as the editor does, through the same function that builds the part. The scene file stays as it is.
- **Bones.** A model whose file has bones or movements gets a `Rig`, and one `Skin` with four bones for each corner. An entity with `Posed` has a place in the buffer of poses, and `opaque.wgsl` moves its corners by the bones there. A mesh without bones pays one comparison for each corner. The scene does not ask who fills the buffer: today it is `ae-gem-animation-client`, whose compute pass runs between culling and drawing. A character has 5 rows for each joint and 3 for each bone, which is 6.8 KB with 53. Characters with a graph (`Figure`) are mixed on the CPU in ticks, and the same pass takes their last two poses. `docs/animation.md` has the plan and the numbers.
- **Crowds** (`crowd.rs`). `crowd_update` runs all scripts of a kind at the same time. They are taken out of the world, so all threads can look at it, and nothing in it can change: no `unsafe` and no locks are needed. New values of components are collected for each type and thread and written at the end, in the same order every time. Chance depends on the tick and on which script it is, and not on the thread. A list of all by their place, and those of other kinds, are made when the first one asks. On an M4 on 2026-12-24, 10,000 that turn and walk take 0.37 ms and not 1.36, 50,000 take 1.75 ms and not 6.79, and a swarm of 50,000 in which each looks at those around it takes 2.76 ms.
- **Controls** (`controls.rs`) are read from `controls.json` of the project, and what the player has chosen instead is among the saved values. Scripts look at `Input` when they ask, so nothing comes a frame late; only for sticks, which have no moment in which they are pressed, the frame before is remembered.
- **Looking around.** A script wishes for a locked pointer in `Input`, and the window or the editor does it, if it is in front. The editor uses `EventCx::lock_pointer` of Astra. `Smooth` treats place and turn each for itself, so a camera that walks in ticks and turns in frames does not tremble.
- **Speed.** `GameSpeed` changes how many ticks there are and never how long one is, so rules give the same results in slow motion.

`cargo bench -p ae-script --bench many` measures these.

- **Saving** (`store.rs`). `Saves` is read when somebody asks for the first value, and written by a thread of its own, at most once in a second and once more when it is dropped. The new file is complete on the disk before it takes the place of the old one.

## Interface of a game

`gems/ui/client`. In each frame, before anything is drawn:

1. **Gather.** Things without another one above them are found, those over places in the world are projected, and what is out of sight or too far away is left out there. The rest is sorted by layer, distance, and the order in the scene (`Order` of `ae-scene`).
2. **Lay out.** One flat list with parents before their children is passed four times: how wide everything wants to be, how wide it is, and the same for heights. Lines are broken in between, as heights depend on them. Nothing is allocated once the lists have grown.
3. **Paint.** The result is a display list of Astra. The pass `interface` runs after `TONE_PASS` and draws it over the finished picture, through a view of the screen that takes colours as they are.

A panel that scrolls moves its children in the second step, and those that are out of sight are not painted. Only the one field that has the focus has an editor (`TextEditor` of `astra-text`). `Input::typed` has letters and repeated keys for it, from the window or from the editor, and while `Input::is_typing`, the keys of `Input` are silent, also in the frame in which writing ends.

A list with 1,000 rows takes 0.05 ms in a frame and one with 10,000 takes 0.5 ms (the same benchmark, on the same computer).

Texts are shaped only when they change. Clicks are compared with what the last picture showed, before scripts run, and `Input::is_covered` keeps them from the game. `Screen` says how large the picture will be, and an editor turns the interface off with it while it looks from elsewhere.

`cargo bench -p ae-gem-ui-client`, on an Apple M4 at 1920 × 1080, with a name and a bar for each monster:

| Monsters | In the world | In the pass |
|---|---|---|
| 1,000, all seen | 0.13 ms | 0.78 ms |
| 10,000, all seen | 1.4 ms | 8.4 ms |
| 10,000, those within 30 m seen | 0.35 ms | 2.1 ms |

## Sound

`gems/audio/client`. A voice is something that goes on, whether or not it is heard. Its time passes in our own list, and only the loudest where the camera is (`Volumes::most`, 48) have a sound in the mixer. When a voice becomes loud enough, it begins there at the place where it would be by now. With more than 256 voices, those that are unheard are looked at in every fourth frame.

Files are read by one thread. Those of more than a megabyte are read while they play. Without loudspeakers all of this goes on, so tests need none.

`cargo bench -p ae-gem-audio-client`: 1,000 sounds take 0.12 ms in a frame, and 10,000 take 1.0 ms. Mixing is in another thread.

## Documentation

`docs/index.md` is the beginning. There are three kinds of pages, all Markdown with a title and a description at the top, so that a site can be made of them later:

- `docs/manual` is written by hand. The code in the pages about scripts and physics is compiled and run by the tests of `ae-gem-physics`, and the pages about the interface and sound by those of their gems.
- `docs/manual/parts.md` lists every part and its settings. A test of `ae-editor` fails if it is old, and says how to write it again.
- `docs/api` has a page for every public type. `ae docs` makes it from the comments in the code: `cargo run -p ae-cli -- docs`. It lets rustdoc write JSON and makes pages of that. The format of the JSON is not stable, so `docs.rs` says for which version it was written and warns about another one. It works in the project of a game too, and never deletes a page that it has not made.

## Tests of the whole

- `crates/astra-engine/tests/outside.rs` builds `tests/outside`, a project that is not in the workspace, with and without an engine gem, and searches the binaries for its name.
- `crates/ae-cli/tests/new.rs` creates a project with `ae new`, runs its tests and starts its server. The project is online from the start: a server, a client that can also play alone, and characters that react at once.

Both keep their builds in `target/tmp`, so only the first run is slow.
