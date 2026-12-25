---
title: "API"
description: "Every public type of Astra Engine and its gems."
generated: true
---

# API

Made from the comments in the code by `ae docs`. Do not edit these pages: change the comment, and run the command again.

## Engine

| Package | What it is |
|---|---|
| [ae-app](ae-app/index.md) | The application, gems, schedules and headless runner of Astra Engine. |
| [ae-core](ae-core/index.md) | Time, logging and other foundations of Astra Engine. |
| [ae-ecs](ae-ecs/index.md) | The entity component system of Astra Engine: bevy_ecs, re-exported in one place. |
| [ae-editor](ae-editor/index.md) | The Astra Engine editor, as a library that projects build with their own gems. |
| [ae-input](ae-input/index.md) | What the player presses and moves, as plain data for Astra Engine. |
| [ae-look](ae-look/index.md) | How things are seen, as plain data for Astra Engine: cameras, light and smooth movement. |
| [ae-platform](ae-platform/index.md) | Windows and input of Astra Engine. |
| [ae-render](ae-render/index.md) | The renderer of Astra Engine: GPU device, render graph and scene. |
| [ae-scene](ae-scene/index.md) | Scene files of Astra Engine: objects with parts, and how they become entities. |
| [ae-scene-client](ae-scene-client/index.md) | Draws the shapes and models of the scenes of Astra Engine. |
| [ae-script](ae-script/index.md) | Scripts of Astra Engine: Rust types that give single objects of a scene their behaviour. |
| [ae-world](ae-world/index.md) | Places in the worlds of Astra Engine. |
| [astra-engine](astra-engine/index.md) | Astra Engine: a 3D game engine for large, persistent, online worlds. |
| [astra-engine-client](astra-engine-client/index.md) | Astra Engine for programs with a window: everything in astra-engine, and drawing. |

## Gems

| Package | What it is |
|---|---|
| [ae-gem-ai](ae-gem-ai/index.md) | A gem for characters that notice, remember, decide and work together, on servers too. |
| [ae-gem-ai-editor](ae-gem-ai-editor/index.md) | The panel of the editor for behaviours: states inside of states, ways, tasks, and what goes on in a game. |
| [ae-gem-animation](ae-gem-animation/index.md) | Skeletons, movements from glTF files, and who does which of them, on servers too. |
| [ae-gem-animation-client](ae-gem-animation-client/index.md) | Characters that move: thousands of them on the GPU, with a part for scenes and functions for scripts. |
| [ae-gem-animation-editor](ae-gem-animation-editor/index.md) | The panel of the editor for animation graphs: states, ways, movements, moments and a preview. |
| [ae-gem-atmosphere-client](ae-gem-atmosphere-client/index.md) | A gem with sky, sun and haze. |
| [ae-gem-audio-client](ae-gem-audio-client/index.md) | Sounds at places in the world, music, and how loud everything is. |
| [ae-gem-clouds-client](ae-gem-clouds-client/index.md) | A gem with volumetric clouds, weather and cloud shadows. |
| [ae-gem-diagnostics](ae-gem-diagnostics/index.md) | A gem that logs how long ticks and gems take. |
| [ae-gem-film](ae-gem-film/index.md) | Films: cameras, characters, sounds, effects and settings on one timeline. |
| [ae-gem-film-client](ae-gem-film-client/index.md) | The cameras, sounds and effects of films. |
| [ae-gem-film-editor](ae-gem-film-editor/index.md) | The panel of the editor for films: cameras, shots, movements, sounds and effects on a timeline. |
| [ae-gem-material-client](ae-gem-material-client/index.md) | Materials that are made of nodes: graphs, and the shaders that they become. |
| [ae-gem-material-editor](ae-gem-material-editor/index.md) | The panel of the editor for materials: nodes, their values, and a preview. |
| [ae-gem-navigation](ae-gem-navigation/index.md) | A gem that finds ways round walls and lets thousands walk them, on servers too. |
| [ae-gem-net](ae-gem-net/index.md) | A gem with connections between clients and a server over QUIC. |
| [ae-gem-physics](ae-gem-physics/index.md) | A gem with rigid bodies: things that fall, roll, collide and push each other, on servers too. |
| [ae-gem-replication](ae-gem-replication/index.md) | A gem that shows the entities of a server to its clients. |
| [ae-gem-status](ae-gem-status/index.md) | A gem with a page that says how a server is doing. |
| [ae-gem-strategic-camera-client](ae-gem-strategic-camera-client/index.md) | A gem with a camera that looks down on the world, as in strategy games. |
| [ae-gem-terrain](ae-gem-terrain/index.md) | A gem with land made of heights: its files, its import from Astra Terrain, and questions about it. |
| [ae-gem-terrain-client](ae-gem-terrain-client/index.md) | Draws the land of ae-gem-terrain, and loads it around the camera. |
| [ae-gem-terrain-editor](ae-gem-terrain-editor/index.md) | The mode of the editor for land: making it, shaping it, and painting its layers. |
| [ae-gem-ui-client](ae-gem-ui-client/index.md) | The interface of a game: texts, buttons, bars and menus, over the picture and over things. |
| [ae-gem-vegetation](ae-gem-vegetation/index.md) | Plants, rocks and whatever else stands on land by the million: painted, or grown by rules. |
| [ae-gem-vegetation-client](ae-gem-vegetation-client/index.md) | Draws the plants of ae-gem-vegetation around the camera. |
| [ae-gem-vegetation-editor](ae-gem-vegetation-editor/index.md) | The mode of the editor for plants: painting them, and rules by which they grow. |
| [ae-gem-vfx](ae-gem-vfx/index.md) | Live Astra VFX effects in Astra Engine. |
| [ae-gem-vfx-client](ae-gem-vfx-client/index.md) | Live Astra VFX effects in Astra Engine. |
| [ae-gem-water](ae-gem-water/index.md) | A gem with a sea: which waves the wind makes, and how high the water is at a place and a moment. |
| [ae-gem-water-client](ae-gem-water-client/index.md) | Draws the sea of ae-gem-water, with the light of the sun and the sky on it. |
