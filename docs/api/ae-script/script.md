---
title: "Script"
description: "What an object does."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/lib.rs"
generated: true
---

# Script

```rust
use astra_engine::prelude::*;
```

What an object does. All times are optional.

Within one tick or frame, all scripts of one kind run, and then those of the next. Which
kind comes first is not promised.

## What it has

| Name | What it does |
|---|---|
| [`awake`](#awake) | Once, before the [`start`](script.md#start) of all scripts that came at the same time. |
| [`start`](#start) | Once, before the first of the others. |
| [`update`](#update) | Every frame. |
| [`late_update`](#late_update) | Every frame, after everything has moved and children have followed their parents. |
| [`fixed_update`](#fixed_update) | Every tick, which always takes the same time. |
| [`crowd_update`](#crowd_update) | Every tick, for thousands: all scripts of this kind run at the same time, on all cores. |
| [`on_collision_enter`](#on_collision_enter) | When the object, or a part of its body, begins to touch something solid. |
| [`on_collision_stay`](#on_collision_stay) | Every tick while it goes on touching something solid, after the one in which that began. |
| [`on_collision_exit`](#on_collision_exit) | When it no longer touches something solid, which may be gone already. |
| [`on_trigger_enter`](#on_trigger_enter) | When something comes into it, if it is a trigger, or when it goes into one. |
| [`on_trigger_stay`](#on_trigger_stay) | Every tick while something stays in it, if it is a trigger, or while it is in one. |
| [`on_trigger_exit`](#on_trigger_exit) | When it is out again. |
| [`on_bump`](#on_bump) | Every tick in which it walks against something that it cannot go through, if it is a character. |
| [`on_sketch`](#on_sketch) | Every frame, if somebody looks at what scripts draw: over the running game, and in the editor also over the scene while nothing runs. |
| [`on_enable`](#on_enable) | When its updates go on after they [rested](me.md#set_running). |
| [`on_disable`](#on_disable) | When its updates begin to [rest](me.md#set_running). |
| [`on_joint_break`](#on_joint_break) | When what held it to something else was pulled too hard and broke. |
| [`on_mouse_enter`](#on_mouse_enter) | When the pointer of the mouse comes over it, or over something inside of it. |
| [`on_mouse_over`](#on_mouse_over) | Every frame while the pointer is over it. |
| [`on_mouse_exit`](#on_mouse_exit) | When the pointer is no longer over it. |
| [`on_mouse_down`](#on_mouse_down) | When the left button is pressed over it. |
| [`on_mouse_drag`](#on_mouse_drag) | Every frame while the button that was pressed over it is held, wherever the pointer is. |
| [`on_mouse_up`](#on_mouse_up) | When the button that was pressed over it is let go, wherever the pointer is. |
| [`on_mouse_click`](#on_mouse_click) | When the button is let go over it, after it was pressed over it. |
| [`on_mouse_right_click`](#on_mouse_right_click) | When the right button is pressed and let go over it. |
| [`on_mouse_middle_click`](#on_mouse_middle_click) | When the middle button, or the wheel, is pressed and let go over it. |
| [`on_mouse_scroll`](#on_mouse_scroll) | When the wheel turns, or a touchpad scrolls, while the pointer is over it. |
| [`on_visible`](#on_visible) | When its own shape comes into the picture or leaves it. |
| [`on_children_changed`](#on_children_changed) | When something comes into it or leaves it, directly and not deeper. |
| [`on_parent_changed`](#on_parent_changed) | When it was put into something else, or taken out. |
| [`on_edit`](#on_edit) | When somebody changes its settings in the editor, or puts it on an object there. |
| [`on_settings_changed`](#on_settings_changed) | When somebody changes its settings while it runs, in the editor or with [`Me::set`](me.md#set). |
| [`on_focus`](#on_focus) | When the player goes to another window or comes back. |
| [`on_pause`](#on_pause) | When the whole game is held from outside, as with the pause of the editor, or goes on. |
| [`on_quit`](#on_quit) | When the game ends, before [`on_destroy`](script.md#on_destroy) of any script. |
| [`on_click`](#on_click) | When a button is clicked, which is this object or anywhere inside of it. |
| [`on_change`](#on_change) | When the player moves a slider, which is this object or anywhere inside of it. |
| [`on_write`](#on_write) | Whenever the player writes something else into a field, which is this object or anywhere inside of it. |
| [`on_enter`](#on_enter) | When the player presses Enter in a field, which ends writing. |
| [`on_destroy`](#on_destroy) | When the object or this script on it goes, and when the game ends. |

### awake

```rust
fn awake(&mut self, me: &mut Me<'_>)
```

Once, before the [`start`](script.md#start) of all scripts that came at the same time. For what
others look for in their `start`.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### start

```rust
fn start(&mut self, me: &mut Me<'_>)
```

Once, before the first of the others.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### update

```rust
fn update(&mut self, me: &mut Me<'_>)
```

Every frame. For what is seen, and for keys that were just pressed.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### late_update

```rust
fn late_update(&mut self, me: &mut Me<'_>)
```

Every frame, after everything has moved and children have followed their parents. For
cameras and whatever else looks at others.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### fixed_update

```rust
fn fixed_update(&mut self, me: &mut Me<'_>)
```

Every tick, which always takes the same time. For rules and movement that must not
depend on how fast the computer is.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### crowd_update

```rust
fn crowd_update(&mut self, me: &mut One<'_>)
```

Every tick, for thousands: all scripts of this kind run at the same time, on all cores.
Each can look at everything and change only itself, with [`One`](one.md) in place of [`Me`](me.md). It
comes after [`fixed_update`](script.md#fixed_update).

**Parameters**

- `me`: [`&mut One<'_>`](one.md)

### on_collision_enter

```rust
fn on_collision_enter(&mut self, me: &mut Me<'_>, hit: &Collision)
```

When the object, or a part of its body, begins to touch something solid. Once for each
two colliders. This and the three below need a gem that notices it, such as physics.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `hit`: [`&Collision`](collision.md)

### on_collision_stay

```rust
fn on_collision_stay(&mut self, me: &mut Me<'_>, other: Entity)
```

Every tick while it goes on touching something solid, after the one in which that began.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_collision_exit

```rust
fn on_collision_exit(&mut self, me: &mut Me<'_>, other: Entity)
```

When it no longer touches something solid, which may be gone already.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_trigger_enter

```rust
fn on_trigger_enter(&mut self, me: &mut Me<'_>, other: Entity)
```

When something comes into it, if it is a trigger, or when it goes into one.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_trigger_stay

```rust
fn on_trigger_stay(&mut self, me: &mut Me<'_>, other: Entity)
```

Every tick while something stays in it, if it is a trigger, or while it is in one.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_trigger_exit

```rust
fn on_trigger_exit(&mut self, me: &mut Me<'_>, other: Entity)
```

When it is out again. What was in there may be gone already.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_bump

```rust
fn on_bump(&mut self, me: &mut Me<'_>, hit: &Collision)
```

Every tick in which it walks against something that it cannot go through, if it is a
character. The ground does not count.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `hit`: [`&Collision`](collision.md)

### on_sketch

```rust
fn on_sketch(&self, me: &Me<'_>)
```

Every frame, if somebody looks at what scripts draw: over the running game, and in the
editor also over the scene while nothing runs. There, `start` was not called yet, and only
settings have their values. For [`Me::draw_line`](me.md#draw_line) and [`Me::draw_ball`](me.md#draw_ball).

It can look at everything and change nothing, as it must not change a scene that somebody
edits. A finished game never calls it.

**Parameters**

- `me`: [`&Me<'_>`](me.md)

### on_enable

```rust
fn on_enable(&mut self, me: &mut Me<'_>)
```

When its updates go on after they [rested](me.md#set_running). Not at its start.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_disable

```rust
fn on_disable(&mut self, me: &mut Me<'_>)
```

When its updates begin to [rest](me.md#set_running). Not at its end.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_joint_break

```rust
fn on_joint_break(&mut self, me: &mut Me<'_>)
```

When what held it to something else was pulled too hard and broke.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_enter

```rust
fn on_mouse_enter(&mut self, me: &mut Me<'_>)
```

When the pointer of the mouse comes over it, or over something inside of it. This and the
nine below need a gem that knows where things are, such as physics, and a collider. The
interface of a game is in front of everything.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_over

```rust
fn on_mouse_over(&mut self, me: &mut Me<'_>)
```

Every frame while the pointer is over it.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_exit

```rust
fn on_mouse_exit(&mut self, me: &mut Me<'_>)
```

When the pointer is no longer over it.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_down

```rust
fn on_mouse_down(&mut self, me: &mut Me<'_>)
```

When the left button is pressed over it.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_drag

```rust
fn on_mouse_drag(&mut self, me: &mut Me<'_>)
```

Every frame while the button that was pressed over it is held, wherever the pointer is.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_up

```rust
fn on_mouse_up(&mut self, me: &mut Me<'_>)
```

When the button that was pressed over it is let go, wherever the pointer is.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_click

```rust
fn on_mouse_click(&mut self, me: &mut Me<'_>)
```

When the button is let go over it, after it was pressed over it.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_right_click

```rust
fn on_mouse_right_click(&mut self, me: &mut Me<'_>)
```

When the right button is pressed and let go over it.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_middle_click

```rust
fn on_mouse_middle_click(&mut self, me: &mut Me<'_>)
```

When the middle button, or the wheel, is pressed and let go over it.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_mouse_scroll

```rust
fn on_mouse_scroll(&mut self, me: &mut Me<'_>, lines: f32)
```

When the wheel turns, or a touchpad scrolls, while the pointer is over it. `lines` is how
far, and more than 0 away from the player.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `lines`: `f32`

### on_visible

```rust
fn on_visible(&mut self, me: &mut Me<'_>, is_visible: bool)
```

When its own shape comes into the picture or leaves it. Something behind a wall counts as
in the picture. Never on a server.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `is_visible`: `bool`

### on_children_changed

```rust
fn on_children_changed(&mut self, me: &mut Me<'_>)
```

When something comes into it or leaves it, directly and not deeper.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_parent_changed

```rust
fn on_parent_changed(&mut self, me: &mut Me<'_>)
```

When it was put into something else, or taken out.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_edit

```rust
fn on_edit(&mut self, object: &mut Edited<'_>)
```

When somebody changes its settings in the editor, or puts it on an object there. No game
has to run, and [`Me`](me.md) is not there. It can correct its own settings and set the other
parts of the same object. That is kept in the scene and undone together with the change.

```rust
use ae_script::{Edited, Script, script};

script! {
    /// Waits for a while that is never the same.
    pub struct Waits {
        least: f32 = 1.0,
        most: f32 = 2.0,
    }
}

impl Script for Waits {
    fn on_edit(&mut self, _: &mut Edited<'_>) {
        self.most = self.most.max(self.least);
    }
}
```

Only settings are kept, and no other fields. A game never calls it.

**Parameters**

- `object`: [`&mut Edited<'_>`](edited.md)

### on_settings_changed

```rust
fn on_settings_changed(&mut self, me: &mut Me<'_>)
```

When somebody changes its settings while it runs, in the editor or with
[`Me::set`](me.md#set). For what it has made of them.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_focus

```rust
fn on_focus(&mut self, me: &mut Me<'_>, has_focus: bool)
```

When the player goes to another window or comes back.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `has_focus`: `bool`

### on_pause

```rust
fn on_pause(&mut self, me: &mut Me<'_>, is_paused: bool)
```

When the whole game is held from outside, as with the pause of the editor, or goes on.
[`Me::set_game_speed`](me.md#set_game_speed) does not count.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `is_paused`: `bool`

### on_quit

```rust
fn on_quit(&mut self, me: &mut Me<'_>)
```

When the game ends, before [`on_destroy`](script.md#on_destroy) of any script.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_click

```rust
fn on_click(&mut self, me: &mut Me<'_>, button: Entity)
```

When a button is clicked, which is this object or anywhere inside of it. So one script on
a menu can answer all of its buttons: `me.other(button).name()` says which one it was.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `button`: `Entity`

### on_change

```rust
fn on_change(&mut self, me: &mut Me<'_>, slider: Entity, value: f32)
```

When the player moves a slider, which is this object or anywhere inside of it.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `slider`: `Entity`
- `value`: `f32`

### on_write

```rust
fn on_write(&mut self, me: &mut Me<'_>, field: Entity)
```

Whenever the player writes something else into a field, which is this object or anywhere
inside of it. The gem of the interface gives the text with `me.other(field).written()`.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `field`: `Entity`

### on_enter

```rust
fn on_enter(&mut self, me: &mut Me<'_>, field: Entity)
```

When the player presses Enter in a field, which ends writing.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `field`: `Entity`

### on_destroy

```rust
fn on_destroy(&mut self, me: &mut Me<'_>)
```

When the object or this script on it goes, and when the game ends.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
