# Astra Engine

A 3D game engine in pure Rust for large, persistent, online worlds. It has a small core and optional packages called **gems**, such as water, terrain, multiplayer and audio. A project adds only the gems it needs, and anyone can write one.

**Status: planning.** There is no code yet. [PROJECT.md](PROJECT.md) has the goals, architecture, roadmap, decisions and open items.

## What it is meant to do

- **Worlds without a fixed edge**, which can grow while the servers are running.
- **Online from the start**, with an authoritative server that needs no GPU.
- **Outdoor scenes seen from above**, from wide views of land and sea down to close range.
- **Rust everywhere:** engine, gems, gameplay, servers and tools.
- **Windows, macOS and Linux.**

## Related projects

- [Astra](https://github.com/astra-3d/astra-gui), the GUI framework that the editor will be built with.
- [Astra Terrain](https://github.com/astra-3d/astra-terrain), a terrain editor whose exports the engine will read.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT licence](LICENSE-MIT), at your option.
