---
title: "Getting started"
description: "From nothing to a scene that runs."
---

# Getting started

The engine needs [Rust](https://rustup.rs). On Linux it also needs `pkg-config` and the development files of libudev, ALSA and fontconfig.

## Look around in the editor

In the folder of the engine:

```sh
cargo run --release -p ae-editor --example editor
```

The first time takes some minutes, as everything is built. Then the editor opens a small yard.

1. Press **Play** at the top, or `⌘P` (`Ctrl P`).
2. Walk with the arrow keys and jump with the space bar. Push the crates, walk up the stairs, and watch the ball on the trampoline.
3. Press **Stop**. The scene is as it was before.
4. Open `scenes/horde.ascene` in the project panel and press **Play**: 5,000 monsters run at you.

## Make something of your own

1. **File**, **New scene** gives you a floor, a box, a sun and a camera.
2. Click the box, and choose **Add a part**, **Body** in the inspector. Now it is no longer fixed.
3. Drag it upwards by its green arrow, and press **Play**. It falls and stays on the floor.

[Scripts](scripts.md) explains how to make it do more.

## A game without the editor

`ae new` makes a project with a client and a server, for a game with several players:

```sh
cargo run -p ae-cli -- new my-game --engine .
cd my-game
cargo run -p my-game-server
```

And in another terminal, `cargo run -p my-game-client`.
