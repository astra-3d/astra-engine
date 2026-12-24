# Astra Engine

A 3D game engine in pure Rust for large, persistent, online worlds. It has a small core and optional packages called **gems**, such as water, terrain, multiplayer and audio. A project adds only the gems it needs, and anyone can write one.

**Status: early.** Applications are made of gems, run at a fixed tick without a window, and can open one in which the GPU culls and draws large numbers of meshes, including glTF models. [PROJECT.md](PROJECT.md) has the goals, roadmap, decisions and open items, and [docs/architecture.md](docs/architecture.md) describes what is built.

[docs/index.md](docs/index.md) is the documentation: a manual, and a page for every type.

## Try it

Needs Rust; `rustup` installs the version in `rust-toolchain.toml` by itself. It has been run on macOS only so far.

```sh
# From the folder that contains astra-engine:
cargo run --manifest-path astra-engine/crates/ae-cli/Cargo.toml -- new my-game --engine astra-engine
cd my-game
cargo run -p my-game-server                     # stop it with Ctrl+C
```

To see 100,000 boxes: `cargo run --release -p astra-engine-client --example field`. To see a model of your own: `cargo run --release -p astra-engine-client --example model -- path/to/model.glb`.

On Linux, windows, gamepads and sound need `pkg-config` and the development files of libudev and ALSA (`libudev-dev libasound2-dev` on Debian and Ubuntu).

To open the editor with a small scene: `cargo run --release -p ae-editor --example editor`. On Linux it needs `pkg-config` and the development files of fontconfig. Its scripts are in `crates/ae-editor/examples/project/scripts`: save one while the editor is open, and it takes over the change.

## What it is meant to do

- **Worlds without a fixed edge**, which can grow while the servers are running.
- **Online from the start**, with an authoritative server that needs no GPU.
- **Outdoor scenes seen from above**, from wide views of land and sea down to close range.
- **Rust everywhere:** engine, gems, gameplay, servers and tools.
- **Windows, macOS and Linux.**

## Related projects

- [Astra](https://github.com/astra-3d/astra-gui), the GUI framework that the editor is built with.
- [Astra Terrain](https://github.com/astra-3d/astra-terrain), a terrain editor whose exports the engine will read.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT licence](LICENSE-MIT), at your option.
