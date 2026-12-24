---
title: "ae-gem-film-client"
description: "The cameras, sounds and effects of films."
source: "gems/film/client"
generated: true
---

# ae-gem-film-client

What is seen and heard of a film.

[`FilmClientGem`](filmclientgem.md) brings [`FilmGem`](../ae-gem-film/filmgem.md) along, and adds the cameras, sounds and effects. While a
film has a camera, the picture is taken from there. The camera of the game stays where it is,
so that no script has to know about it.

## Features

`audio`, which is on, plays sounds with `ae-gem-audio-client`. `vfx` shows effects with
`ae-gem-vfx-client`. The game adds those gems itself.

## Network

Nothing here is sent. See `ae-gem-film`.

It also has everything of [ae-gem-film](../ae-gem-film/index.md).

## Structs

| Name | What it is |
|---|---|
| [`FilmClientGem`](filmclientgem.md) | Lets films play, and shows them. |
| [`Shooting`](shooting.md) | The part of [`Update`](../ae-app/update.md) in which the picture goes over to the cameras of films, after everything that moves the camera of the game. |
