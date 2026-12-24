---
title: "Films"
description: "Cameras, characters, sounds and effects together on one timeline."
---

# Films

A film tells a part of the story by itself: cameras show it, characters go and speak, lamps go out, and something is heard. Everything is on one timeline, in a file that ends with `.afilm`. In Unity this is Timeline with Cinemachine, and in Unreal the Sequencer.

Films are a gem, so a game has them only if it asks for them:

```rust
use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_film_client::FilmClientGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(AnimationClientGem)
    .add_gem(AudioClientGem::default())
    .add_gem(FilmClientGem);
```

For effects, turn on the feature `vfx` of `ae-gem-film-client` and add the gems of `ae-gem-vfx-client`. A server uses `FilmGem` of `ae-gem-film`: there characters move, but nothing is seen or heard.

## The panel

Add the panel to your project with `.panel(ae_gem_film_editor::panel())`. Open the scene in which the film plays, then a film with a double click, or make a new one with the button at the top left of the panel.

The picture shows the scene, without its scripts and without falling bodies, so only the film moves anything. Below it is the timeline.

| In the picture | |
|---|---|
| Right button | Look around |
| Middle button, or Shift | Move along |
| Wheel | Nearer and further away |
| Click a camera or a ball | Choose it |
| W, E | Handles that move, or that turn |
| Space | Play and pause |

**The eye** at the top shows the film as the player will see it, through its shots. Without it you walk around freely, and see the cameras and the way that the chosen one takes.

Whatever you move or turn gets a key at the time that is shown. So: go to a time, move it, go to another time, move it again.

**The plus** adds something at the time that is shown. Select an object in the hierarchy first, and it offers what this object can do.

| On the timeline | |
|---|---|
| Drag the numbers at the top | Go to a time |
| Double click a line | A new key or block there |
| Drag a key or a block | Another time. Drag beside them to choose several |
| Drag the end of a block | Longer or shorter |
| Ctrl or Cmd with C and V, Delete | Copy, paste, take away |
| Ctrl or Cmd with Z | Undo, as everywhere |
| Ctrl or Cmd and the wheel | A closer look |

## What is in a film

**Cameras** are only in the film, not in the scene. The plus makes one that stands where you look from. **Looks at** keeps it turned to an object, and **Goes with** takes it along with one. **Trembles** makes it look as if somebody held it; 1 is a calm hand.

**Shots** say which camera is seen when. A new one is a cut. With **Goes over in** the picture moves from the camera before to this one. The shot *Game* is the camera of the game, so a film can end where the player goes on. Where there is no shot, the game has its camera too.

**Characters and other things** have a line for where they are, one for their movements, one for their face, and one for each setting that changes, such as how bright a lamp is or what a text says. Movements are chosen by name, and go over softly into each other. Feet do not slide if someone walks as far as the movement does; a walk goes about one metre in a second.

**Scripts wait** lets the scripts of an object rest during the film, so that they do not pull at it too. In any case the film has the last word.

**Sounds** come from an object or are heard everywhere, and **effects** stay at a place or go with an object.

**Marks** are moments that scripts hear.

**Goes back** puts everything where it was before the film when it ends. Otherwise it stays as the film leaves it.

## Playing one

Give any object the part **Film** and choose the file. With **At once** it begins with the game. Otherwise a script says when, with the functions of [`Filmed`](../api/ae-gem-film/filmed.md):

```rust
use ae_gem_film_client::{Cue, FilmEnded, Filmed};
use astra_engine_client::prelude::*;

script! {
    /// Tells the story when somebody comes to the gate.
    pub struct Gate {}
}

impl Gate {
    fn told(&mut self, me: &mut Me, cue: &Cue) {
        // A mark of the film.
        if cue.name == "open" {
            me.turn(Vec3::Y * 90.0);
        }
    }

    fn over(&mut self, _: &mut Me, _: &FilmEnded) {
        println!("now it is your turn");
    }
}

impl Script for Gate {
    fn start(&mut self, me: &mut Me) {
        me.listen(Self::told);
        me.listen(Self::over);
        me.play_film("films/gate.afilm");
    }

    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::Escape) {
            me.skip_film();
        }
    }
}
```

`skip_film` goes to the end, and still tells every mark on the way, so a game does not miss that the gate was opened. `is_film_on` says whether the player only looks on for now. Many films can play at once, for example one for each group of people in a town; if several have cameras, the one that began last is seen.

A film finds its objects by their number in the scene, or by their name if the scene was made again.

## Limits

A film does not change what bodies of the [physics](physics.md) do: something that falls goes on falling unless the film says where it is. Films are not sent over the network. A game that wants everybody to see one tells each client when it begins.
