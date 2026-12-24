---
title: "The editor"
description: "Scenes, objects and parts, and how to change them."
---

# The editor

## What a scene is

A scene is a tree of **objects**. An object has a name and a place, and nothing else by itself. What it is, its **parts** say: a shape is seen, a light shines, a body falls, a script does what you write. [Parts](parts.md) lists them all.

An object can be inside of another one, and then it moves along with it. Its place is seen from there.

Scenes are files that end in `.ascene`. They are text, so two versions can be compared.

## The panels

| Panel | What it is for |
|---|---|
| Hierarchy | All objects. Drag one onto another to put it inside |
| Scene | The scene from any side, to work on it |
| Game | What the player sees, through the camera of the scene |
| Inspector | The selected object with its parts |
| Project | The files of the project |
| Console | What the game and the scripts say. A double click opens the line of a script |
| Gems | The gems of the game, and how long each takes |
| Controls | What the player can do, and with which keys, buttons and sticks |
| Film | Cameras, characters, sounds and effects over time, see [Films](films.md#the-panel). It comes from a gem, and other gems can bring panels too |

Drag a panel by its tab to put it somewhere else. **Window**, **Layouts** has some arrangements and keeps your own.

## Files with a screen of their own

Materials, graphs of characters and movements need room. A double click on such a file in the project panel opens it in place of all panels, with a tab at the top of the window. The first tab is always the scene. Several files can be open, and they are open again the next time. The cross or ⌘W closes a tab. Changes are saved by themselves.

## Modes of the scene

The buttons on top of the scene say what the pointer does in it. The arrow selects and moves things. The others come from gems, such as the brush for [painting](materials.md#painting). While such a mode is on, its settings are at the left of the picture, and the bar at the bottom says which keys it has. Escape goes back to the arrow.

## Many of the same

A coin, a guard or a tree often stands in a scene many times. Give it a file of its own:

1. Click it with the right mouse button and choose **Make a file of it**. The editor writes `objects/Coin.aobject`, with everything that is inside of the object, and the object is linked to that file from now on.
2. Drag the file from the project panel into the scene for every other one.

Open the file with a double click, change it and save it. All objects that are linked to it change, in every scene.

What you set at one of them in the inspector is only its own, and stays when the file changes. **Back to the default** gives it that of the file again. What is inside of a linked object is changed in the file. For one that goes its own way, choose **Unlink from its file**.

Files of objects can be inside of each other: a street with ten lanterns has ten links to the file of the lantern. Settings that point to objects outside of the file are left out when it is made.

## What the picture shows

The half-filled circle on top of the scene opens a menu. It is in **View**, **Show** too.

| Choice | What you see |
|---|---|
| Light | The scene as in the game |
| Triangles | Each triangle in a colour of its own |
| Cells | Groups of up to 128 triangles that are drawn together |
| Detail | Red has all triangles of the file, blue has few |
| Moving | Orange is where corners are on their way to another one |
| Statistics | Numbers over the scene and the game: how long the graphics card needs, how many triangles there are and how many are drawn, and memory |

All but Light and Statistics are about models whose **LOD** is Regolith. Everything else is grey then. The scene `rocks` of the example project has 198 rocks of 109,114 triangles each to try it with.

## Lines of scripts

Scripts can draw lines in the scene and in the game, such as how far a guard sees. The pencil on top of both panels turns them on and off. [Scripts](scripts.md#seeing-what-a-script-does) tells how to draw them.

## Keys

On Windows and Linux, `⌘` is `Ctrl`.

| Keys | What they do |
|---|---|
| Right mouse button | Look around. With `W` `A` `S` `D` you fly |
| Middle mouse button | Move the view sideways |
| Wheel | Nearer and further |
| `F` | Show what is selected |
| `W` `E` `R` | Move, turn, change the size |
| `⌘P` | Play and stop |
| `⌘D` | Duplicate |
| `⌘G` | Put into a group |
| `⌘Z` | Undo |

**Help**, **Shortcuts** shows all of them.

## While the game runs

The game has a world of its own, so nothing that it does changes the scene. What *you* change while it runs goes to both and stays after you stop. That is good for finding the right speed or mass.

### What a character thinks

Hold `Alt` and click a character in the running game, or pause and click it. Selecting it in the **Hierarchy** does the same. A card in the corner of the picture says what goes on in its head: its state, what its plan does and how good each choice looked, whom it notices, its squad and its turn, and where it goes. What a script says with `me.note("mood", "fine")` is there too.

In the picture you see:

- how far and how wide it sees, in blue when it is calm, yellow when it suspects something, and red when it knows of an enemy,
- a cross where it thinks that others are, with a line to those whom it sees,
- a white line for the way that it goes, also over jumps and ladders,
- green lines to the others of its squad, and a green cross at the place where it hides or shoots from.

The pencil on top of the picture turns all of it on and off. Only what is selected is asked, so this costs nothing for the rest.
