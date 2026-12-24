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

Drag a panel by its tab to put it somewhere else. **Window**, **Layouts** has some arrangements and keeps your own.

## Many of the same

A coin, a guard or a tree often stands in a scene many times. Give it a file of its own:

1. Click it with the right mouse button and choose **Make a file of it**. The editor writes `objects/Coin.aobject`, with everything that is inside of the object, and the object is linked to that file from now on.
2. Drag the file from the project panel into the scene for every other one.

Open the file with a double click, change it and save it. All objects that are linked to it change, in every scene.

What you set at one of them in the inspector is only its own, and stays when the file changes. **Back to the default** gives it that of the file again. What is inside of a linked object is changed in the file. For one that goes its own way, choose **Unlink from its file**.

Files of objects can be inside of each other: a street with ten lanterns has ten links to the file of the lantern. Settings that point to objects outside of the file are left out when it is made.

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
