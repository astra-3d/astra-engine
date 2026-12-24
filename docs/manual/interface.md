---
title: "Interface"
description: "Texts, buttons, menus, and names over things."
---

# Interface

The interface of a game is a gem, so a game has it only if it asks for it:

```rust
use ae_gem_ui_client::UiClientGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(UiClientGem);
```

Then the editor has a menu **Object → Interface**. Everything in it is an object like any other, with a **Place on the screen** and something to see:

| Part | What it is | In Unity |
|---|---|---|
| **Text** | Words and numbers | Text |
| **Button** | Something to click on | Button |
| **Panel** | An area that puts what is inside of it in a column or a row | Image with a Layout Group |
| **Bar** | How much there is of something, such as health | Slider without a handle |
| **Slider** | A number that the player sets | Slider |
| **Switch** | Something to turn on and off | Toggle |
| **Text field** | A line that the player writes, such as a name | Input Field |
| **Picture** | A PNG or JPEG file | Image |

You see it in the Game view, and in the Scene view as long as something of it is selected. [Parts](parts.md) has every setting.

## Where things are

**Side** is the side of the screen to which something is put, and **Across** and **Down** move it inwards from there. A screen is always 1080 high, however many pixels it has, so an interface looks the same everywhere.

A width or height of 0 is as large as what is inside. **Fills** takes all the room that there is, so buttons in a column all get the same width with **Fills: The width**.

An object inside of a panel is put into its column or row, in the order of the hierarchy.

## Lists that scroll

Turn on **Scrolls** in a panel, and what does not fit is reached with the wheel, by pulling the thumb at its side, or with the arrow keys. **List that scrolls** in the menu makes one. Give it a height, or it is as high as the screen allows. `me.scroll_to(1.0)` goes to the end, such as for a new line in a chat.

## Menus that open later

Turn on **Hidden at first** in the place of a menu, and the game begins without it. A script opens it with `me.show()` and closes it with `me.hide()`. In the editor it is only seen while it or something inside of it is selected, so menus do not lie on top of each other.

## Clicks

A script on a menu hears about everything inside of it, so one script is enough for all its buttons:

```rust
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

script! {
    /// The menu while the game is paused. It is on the panel.
    pub struct PauseMenu {}
}

impl Script for PauseMenu {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::Escape) {
            me.set_game_speed(0.0);
            me.show();
            // The arrow keys and Enter begin here, or a gamepad.
            if let Some(button) = me.child("Go on") {
                me.other(button).focus();
            }
        }
    }

    fn on_click(&mut self, me: &mut Me, button: Entity) {
        match me.other(button).name() {
            "Go on" => {
                me.set_game_speed(1.0);
                me.hide();
            }
            "Quit" => me.quit(),
            _ => {}
        }
    }
}
```

`on_change(&mut self, me, slider, value)` is the same for sliders and switches, which give 1 for on and 0 for off.

## Writing

`on_write` is called whenever the player writes something else into a field, and `on_enter` when they press Enter, which ends writing:

```rust
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

script! {
    /// Asks for a name. It is on a panel with a field inside of it.
    pub struct AskName {}
}

impl Script for AskName {
    fn start(&mut self, me: &mut Me) {
        // The player can write at once, without a click.
        if let Some(field) = me.child("Name") {
            me.other(field).focus();
        }
    }

    fn on_enter(&mut self, me: &mut Me, field: Entity) {
        let name = me.other(field).written().to_owned();
        me.save("name", &name);
        me.hide();
    }
}
```

Selecting, copying, undoing and writing Japanese or Chinese work as in other programs. While somebody writes, no key is held or pressed for the game, so nobody runs away while writing a W. Escape ends it without `on_enter`. A field has one line and shows what is written, so it is not for passwords.

## Clicks and the game

A click on a button or a panel does not reach the game: `me.button_pressed` and `me.pointed` know nothing of it.

## Changing it

[`Interface`](../api/ae-gem-ui-client/interface.md) gives `me` a few functions. `write` changes a text, and `set_value` a bar, a slider or a switch:

```rust
use ae_gem_ui_client::Interface;
use astra_engine_client::prelude::*;

script! {
    /// Shows its health in a bar inside of it, which is over its head.
    pub struct Monster {
        health: f32 = 100.0,
    }
}

impl Script for Monster {
    fn on_collision_enter(&mut self, me: &mut Me, hit: &Collision) {
        self.health -= hit.speed;
        if let Some(bar) = me.child("Health") {
            me.other(bar).set_value(self.health);
        }
        if let Some(name) = me.child("Name") {
            me.other(name).write(format!("{:.0} left", self.health));
        }
    }
}
```

Everything else goes with `set`, such as `me.set("text", "color", Hue::hex(0xFF5040))`.

## Over things

With **Where: Over its object**, a text or a bar is not at a side of the screen but over the place of its object in the world. Put it inside of a monster, a little above its head, and it moves along. **Seen up to** says from how far away. It is also seen through walls.

1,000 monsters with a name and a health bar, all in sight, take about 0.9 ms in a frame on an Apple M4. Those out of sight or too far away cost almost nothing.
