---
title: "ae-gem-ui-client"
description: "The interface of a game: texts, buttons, bars and menus, over the picture and over things."
source: "gems/ui/client"
generated: true
---

# ae-gem-ui-client

The interface of a game: texts, buttons, bars and menus, over the picture and over things.

Everything is an object of the scene with a [`Place`](place.md) and something to see, such as a [`Text`](text.md)
or a [`Button`](button.md), so it is built in the editor like the rest of a game. What is inside of a
[`Panel`](panel.md) can be put in a row or a column. An object that is not on the screen but [over its
place](Place::over) in the world is a name or a health bar.

Scripts change it with [`Interface`](interface.md), and hear about it in
`on_click` and
`on_change`.

```rust
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

script! {
    /// Counts how often its button was clicked.
    struct Counter { count: u32 }
}
impl Script for Counter {
    fn on_click(&mut self, me: &mut Me, button: Entity) {
        self.count += 1;
        me.other(button).write(format!("{} times", self.count));
    }
}
```

## Size

Lengths are in points, and a screen is 1080 points high. So an interface looks the same on a
small window and on a large screen, and its letters are sharp on both. On a screen that is
narrower than 4 to 3, it is 1440 points wide instead.

## Speed

A text is set once and kept until it changes. Things over places that are out of sight or too
far away are left out before anything else is done for them. `cargo bench -p
ae-gem-ui-client` measures thousands of names with health bars.

## Limits

A [`Field`](field.md) has one line and does not hide what is written, so it is not for passwords. What is
over a thing is also seen through walls.

## Network

Nothing here is sent. An interface belongs to one player, and shows what the others have sent.

## Structs

| Name | What it is |
|---|---|
| [`Bar`](bar.md) | How much there is of something, such as health. |
| [`Button`](button.md) | Something to click on. |
| [`Field`](field.md) | A line of text that the player writes, such as a name. |
| [`Panel`](panel.md) | An area behind what is inside of it. |
| [`Picture`](picture.md) | A picture from a file. |
| [`Place`](place.md) | Where something of the interface is, and how large. |
| [`Scrolled`](scrolled.md) | How far a [`Panel`](panel.md) that scrolls is scrolled, in points. |
| [`Shaped`](shaped.md) | A text as it is drawn. |
| [`Slider`](slider.md) | A number that the player sets. |
| [`Switch`](switch.md) | Something that the player turns on and off. |
| [`Text`](text.md) | A text. |
| [`UiClientGem`](uiclientgem.md) | Draws the interface and tells scripts what the player does with it. |

## Enums

| Name | What it is |
|---|---|
| [`Inside`](inside.md) | How the things in a [`Panel`](panel.md) are arranged. |

## Traits

| Name | What it is |
|---|---|
| [`Interface`](interface.md) | The interface for [`Me`](../ae-script/me.md). |

## Functions

### shown

```rust
fn shown(world: &World) -> usize
```

How many things of the interface the last picture has.

**Parameters**

- `world`: `&World`

**Returns** `usize`

## Constants

### BAR

```rust
const BAR: &str = "bar";
```

The key of the part that shows how much there is of something.

### BUTTON

```rust
const BUTTON: &str = "button";
```

The key of the part that can be clicked.

### FIELD

```rust
const FIELD: &str = "field";
```

The key of the part into which the player writes.

### INTERFACE_PASS

```rust
const INTERFACE_PASS: &str = "interface";
```

The name of the pass that draws the interface over the finished picture.

### PANEL

```rust
const PANEL: &str = "panel";
```

The key of the part that is an area behind others, and puts them in a row or a column.

### PICTURE

```rust
const PICTURE: &str = "picture";
```

The key of the part that shows a picture.

### PLACE

```rust
const PLACE: &str = "place";
```

The key of the part that says where something of the interface is.

### SLIDER

```rust
const SLIDER: &str = "slider";
```

The key of the part with which the player sets a number.

### SWITCH

```rust
const SWITCH: &str = "switch";
```

The key of the part that the player turns on and off.

### TEXT

```rust
const TEXT: &str = "text";
```

The key of the part that shows a text.
