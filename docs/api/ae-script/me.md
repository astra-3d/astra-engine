---
title: "Me"
description: "The object that a script is on, and through it the whole world."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/me.rs"
generated: true
---

# Me

```rust
use astra_engine::prelude::*;
```

The object that a script is on, and through it the whole world.

Places are in metres from the middle of the world. Very far away, use
[`place`](me.md#place), which stays exact.

## Functions

| Name | What it does |
|---|---|
| [`pressed`](#pressed) | Whether the player has just pressed a control, such as `"Jump"`. |
| [`held`](#held) | Whether the player holds a control. |
| [`released`](#released) | Whether the player has just let go of a control. |
| [`strength`](#strength) | How far a control is pressed, from 0 to 1. |
| [`steer`](#steer) | Where the player wants to go, by the controls `Ahead`, `Back`, `Left` and `Right`. x is to the right and -z ahead, and it is never longer than 1. |
| [`control_names`](#control_names) | The names of all controls, for a menu in which the player can change them. |
| [`control_text`](#control_text) | What a control is done with, as people call it, such as `Space`. |
| [`ask_for_control`](#ask_for_control) | Waits for the player to press something, which does this control from then on. |
| [`asked_control`](#asked_control) | The control for which the player is to press something now. |
| [`reset_controls`](#reset_controls) | Gives all controls back what the game came with. |
| [`data`](#data) | The settings of a script in the file of an object, without making that object: what a sword costs, how strong the next monster is. |
| [`dice`](#dice) | The chance of the whole game, with more than the functions here: `me.dice().shuffle(&mut cards)`. |
| [`set_seed`](#set_seed) | Lets chance go the same way every time, such as for the same level again. |
| [`random`](#random) | Any number from 0 up to, but not, 1. |
| [`random_in`](#random_in) | Any number in a range, as in `me.random_in(0.5..=2.0)`. |
| [`random_whole`](#random_whole) | Any whole number in a range, with both ends: `me.random_whole(1..=6)` is a dice. |
| [`chance`](#chance) | Whether something happens that does so in this part of all cases, from 0 to 1. |
| [`pick`](#pick) | Any of several things. |
| [`random_way`](#random_way) | Any direction, with a length of 1. |
| [`has_tag`](#has_tag) | Whether it has a word in its part **Tags**, as in `me.other(hit).has_tag("enemy")`. |
| [`tagged`](#tagged) | All objects with a word in their part **Tags**. |
| [`nearest_tagged`](#nearest_tagged) | The nearest other object with a word, up to a distance. |
| [`add_tag`](#add_tag) | Gives it one more word, while the game runs. |
| [`remove_tag`](#remove_tag) | Takes a word away. |
| [`bearer`](#bearer) | Who has a kind of script: the object itself, or the nearest one that it is inside of. |
| [`all_inside`](#all_inside) | All objects with a kind of script inside of it, however deep, and itself if it has one. |
| [`all_near`](#all_near) | All other objects with a kind of script up to a distance, the nearest first. |
| [`ask`](#ask) | Lets a script of the object do something now, and gives back what that gives. |
| [`create`](#create) | Puts a new object with nothing on it into the world. |
| [`add`](#add) | Puts a script on the object, with its usual settings. |
| [`add_part`](#add_part) | Gives the object a part with its usual settings, such as `"light"`, for [`set`](me.md#set). |
| [`save_game`](#save_game) | Saves the whole game under a name, once all scripts have run: the scene, which objects are gone, where the others are, those that were made, their parts, and of each script all settings and the fields with `#[saved]`. |
| [`load_game`](#load_game) | Goes on with a saved game, once all scripts have run. |
| [`saved_games`](#saved_games) | All games that were saved, the newest first. |
| [`delete_game`](#delete_game) | Deletes a saved game for good. |
| [`new_game`](#new_game) | Begins a new game with a scene: nothing is [remembered](me.md#remembered) any more, and what was [kept](me.md#keep) goes too. |
| [`is_resumed`](#is_resumed) | Whether the object was there already when the game was saved that goes on now. |
| [`remember`](#remember) | Remembers a value in all scenes of this game, such as the chapter or what was said to whom. |
| [`remembered`](#remembered) | What this game [remembers](me.md#remember) under a name. |
| [`of`](#of) | An object as a script in a tick has it, for gems and tests that come from outside. |
| [`entity`](#entity) | The object. |
| [`other`](#other) | Another object, to do the same things with it. |
| [`is_there`](#is_there) | Whether the object is still there. |
| [`name`](#name) | Its name in the scene. |
| [`print`](#print) | Writes a line into the log, with the name of the object. |
| [`delta`](#delta) | Seconds since the last frame, or the length of a tick in [`fixed_update`](script.md#fixed_update). |
| [`time`](#time) | Seconds that the game has run. |
| [`real_delta`](#real_delta) | Seconds since the last frame as a clock shows them, also while the game is paused. |
| [`game_speed`](#game_speed) | How fast the time of the game goes. |
| [`set_game_speed`](#set_game_speed) | Lets the whole game go slower or faster, up to 10. |
| [`place`](#place) | Where it is, exact at any distance. |
| [`set_place`](#set_place) | Puts it somewhere. |
| [`position`](#position) | Where it is, in metres from the middle of the world. |
| [`set_position`](#set_position) | Puts it somewhere, in metres from the middle of the world. |
| [`walk`](#walk) | Moves it along the axes of the world. |
| [`walk_ahead`](#walk_ahead) | Moves it along its own axes: x is to its right, y is up, and -z is ahead. |
| [`rotation`](#rotation) | How it is turned. |
| [`set_rotation`](#set_rotation) | Turns it to a direction of its own. |
| [`turn`](#turn) | Turns it further, by degrees around the x, y and z axes of the world. |
| [`turn_own`](#turn_own) | Turns it further, by degrees around its own x, y and z axes. |
| [`look_at`](#look_at) | Turns its front to a place, with its head up. |
| [`move_towards`](#move_towards) | Moves it towards a place by at most `step` metres. |
| [`turn_towards`](#turn_towards) | Turns its front towards a place by at most so many degrees, with its head up. |
| [`distance_to`](#distance_to) | How far another object is away. |
| [`forward`](#forward) | The direction of its front. |
| [`right`](#right) | The direction to its right. |
| [`scale`](#scale) | How large it is along its own axes. |
| [`set_scale`](#set_scale) | Makes it larger or smaller. |
| [`input`](#input) | Keys, the mouse and gamepads. |
| [`key`](#key) | Whether a key is held. |
| [`key_pressed`](#key_pressed) | Whether a key was pressed in this frame. |
| [`key_released`](#key_released) | Whether a key was let go in this frame. |
| [`axis`](#axis) | -1 while the first key is held, 1 while the second is, and 0 for none or both. |
| [`lock_pointer`](#lock_pointer) | Hides the pointer of the mouse and holds it in the middle, for games in the first person, or gives it back, for menus. |
| [`is_pointer_locked`](#is_pointer_locked) | Whether the pointer is locked now. |
| [`look_input`](#look_input) | How far the player looks around in this frame, in degrees: x to the right and y up. |
| [`from_camera`](#from_camera) | A way as the player sees it, as one on level ground: with [`steer`](me.md#steer), up on the screen is away from the camera. |
| [`camera`](#camera) | The object with the camera through which the player sees. |
| [`pointer_ray`](#pointer_ray) | From the camera through the pointer: where it begins, and its direction. |
| [`button_pressed`](#button_pressed) | Whether a mouse button was pressed in this frame. |
| [`button_released`](#button_released) | Whether a mouse button was let go in this frame. |
| [`button`](#button) | Whether a mouse button is held. |
| [`find`](#find) | The first object with a name. |
| [`find_all`](#find_all) | All objects with a name. |
| [`all`](#all) | All objects with a kind of script, as in `me.all::<Monster>()`. |
| [`nearest`](#nearest) | The nearest other object with a kind of script, up to a distance. |
| [`parent`](#parent) | What it is directly inside of. |
| [`children`](#children) | What is directly inside of it. |
| [`child`](#child) | Something with a name inside of it, however deep. |
| [`set_parent`](#set_parent) | Puts it into another object, or takes it out with `None`. |
| [`hide`](#hide) | Does not draw it and what is inside of it for now. |
| [`show`](#show) | Draws it again, with everything inside of it. |
| [`is_hidden`](#is_hidden) | Whether it is hidden. |
| [`set`](#set) | Changes anything that the inspector shows, while the game runs. |
| [`setting`](#setting) | What a setting is now, as in `me.setting::<f32>("light", "strength")`. |
| [`set_running`](#set_running) | Lets the updates of a script on the object rest, or go on. |
| [`is_running`](#is_running) | Whether the object has a script of this kind that does not [rest](me.md#set_running). |
| [`position_of`](#position_of) | Where another object is, in metres from the middle of the world. |
| [`turn_off`](#turn_off) | Takes a part away until it is [turned on](me.md#turn_on) again, once the script has done what it does now. |
| [`turn_on`](#turn_on) | Gives back a part that was turned off, as it was set. |
| [`quit`](#quit) | Ends the game. |
| [`target`](#target) | The object that was chosen in the editor for a field. |
| [`spawn`](#spawn) | Puts another one of an object of the scene into the world, with everything inside of it, at a place. |
| [`spawn_target`](#spawn_target) | The same with an object that was chosen in the editor for a field. |
| [`spawn_pattern`](#spawn_pattern) | Makes a new one of an object that has a file of its own, at a place. |
| [`destroy`](#destroy) | Takes the object out of the world, with everything inside of it, once the script has done what it does now. |
| [`get`](#get) | A component of the object. |
| [`get_mut`](#get_mut) | A component of the object, to change it. |
| [`insert`](#insert) | Gives the object a component. |
| [`script`](#script) | Another script on the object. |
| [`resource`](#resource) | Something that there is only one of in the world, such as a list of scores. |
| [`peek`](#peek) | The whole world, only to look at it. |
| [`is_tick`](#is_tick) | Whether it is asked in a tick, and not in a frame. |
| [`world`](#world) | The whole world, for everything that is not here. |
| [`listen`](#listen) | Hears everything of a type that is said to the object, from now on. |
| [`send`](#send) | Says something to all scripts of an object that [listen](me.md#listen) to it. |
| [`send_all`](#send_all) | Says something to everybody who listens to it, such as that the game is won. |
| [`note`](#note) | Says something about this object, such as `me.note("fear", self.fear)`. |
| [`open_scene`](#open_scene) | Shows another scene of the project, such as `"scenes/cave.ascene"`, once all scripts have run. |
| [`restart_scene`](#restart_scene) | Begins the scene from its start. |
| [`scene`](#scene) | The path of the scene that was opened last. |
| [`load_scene`](#load_scene) | Reads another scene of the project with its models while the game goes on, so that [`open_scene`](me.md#open_scene) or [`add_scene`](me.md#add_scene) need not wait for the disk. |
| [`scene_loaded`](#scene_loaded) | How much of a scene was read since [`load_scene`](me.md#load_scene), from 0 to 1, for a bar. |
| [`add_scene`](#add_scene) | Puts another scene into this one, with its middle at a place: a house of which one goes into the rooms, or the next piece of a world. |
| [`keep`](#keep) | Lets the object stay when another scene is opened, with everything inside of it, such as the hero with all that they carry, or music. |
| [`is_selected`](#is_selected) | Whether it is selected in the editor, for lines that would be too many on all objects: `if me.is_selected()` in [`on_sketch`](script.md#on_sketch). |
| [`draw_line`](#draw_line) | Draws a line that the editor shows over the running game, for so many seconds, or only now with 0. |
| [`draw_ball`](#draw_ball) | Draws a ball of lines, as [`draw_line`](me.md#draw_line) does. |
| [`draw_box`](#draw_box) | Draws the edges of a box with a middle, a turn and a size. |
| [`draw_arrow`](#draw_arrow) | Draws an arrow, such as for a speed. |
| [`draw_path`](#draw_path) | Draws lines from each place to the next, such as for a way. |
| [`steps`](#steps) | Does one thing after the other, with time in between. |
| [`save`](#save) | Keeps a value until the next time that the game runs: numbers, texts, lists, and types of your own that have `serde::Serialize`. |
| [`saved`](#saved) | What was kept under a name. |
| [`forget`](#forget) | Forgets what was kept under a name. |
| [`after`](#after) | Does something once, after some seconds, in a tick. |
| [`every`](#every) | Does something again and again, the first time after `seconds`. |
| [`over`](#over) | Does something in every frame for some seconds, such as fading or opening. |
| [`cancel`](#cancel) | Lets something not happen, or stops it. |
| [`cancel_all`](#cancel_all) | Stops everything that a script on the object wanted to do later: `me.cancel_all::<Self>()`. |
| [`is_waiting`](#is_waiting) | Whether something will still happen. |

### pressed

```rust
fn pressed(&self, control: &str) -> bool
```

Whether the player has just pressed a control, such as `"Jump"`. Ask in
[`update`](script.md#update), as there can be frames without a tick.

The panel Controls of the editor has them all.

**Parameters**

- `control`: `&str`

**Returns** `bool`

### held

```rust
fn held(&self, control: &str) -> bool
```

Whether the player holds a control.

**Parameters**

- `control`: `&str`

**Returns** `bool`

### released

```rust
fn released(&self, control: &str) -> bool
```

Whether the player has just let go of a control.

**Parameters**

- `control`: `&str`

**Returns** `bool`

### strength

```rust
fn strength(&self, control: &str) -> f32
```

How far a control is pressed, from 0 to 1. Keys are 0 or 1, and sticks and triggers are
also something between.

**Parameters**

- `control`: `&str`

**Returns** `f32`

### steer

```rust
fn steer(&self) -> Vec3
```

Where the player wants to go, by the controls `Ahead`, `Back`, `Left` and `Right`. x is
to the right and -z ahead, and it is never longer than 1.

**Returns** `Vec3`

### control_names

```rust
fn control_names(&self) -> Vec<String>
```

The names of all controls, for a menu in which the player can change them.

**Returns** `Vec<String>`

### control_text

```rust
fn control_text(&self, control: &str) -> String
```

What a control is done with, as people call it, such as `Space`. For the device that the
player used last, so a hint in the game is always right.

**Parameters**

- `control`: `&str`

**Returns** `String`

### ask_for_control

```rust
fn ask_for_control(&mut self, control: &str)
```

Waits for the player to press something, which does this control from then on. It is kept
for the next time that the game runs. Escape leaves it as it was.

**Parameters**

- `control`: `&str`

### asked_control

```rust
fn asked_control(&self) -> Option<&str>
```

The control for which the player is to press something now.

**Returns** `Option<&str>`

### reset_controls

```rust
fn reset_controls(&mut self)
```

Gives all controls back what the game came with.

### data

```rust
fn data<S: Script>(&mut self, of: &Pattern) -> Option<Arc<S>>
```

The settings of a script in the file of an object, without making that object: what a sword
costs, how strong the next monster is. Nothing if none was chosen, or if the object has no
such script.

The file is read once, and all who ask get the same. It is what is set in the editor;
nobody has called `start`.

```rust
use ae_script::{Me, Pattern, Script, script};

script! {
    /// Something to buy.
    pub struct Item {
        /// What it costs.
        price: u32 = 10,
    }
}

impl Script for Item {}

fn sum(me: &mut Me, basket: &[Pattern]) -> u32 {
    let items = basket.iter().filter_map(|item| me.data::<Item>(item));
    items.map(|item| item.price).sum()
}
```

**Parameters**

- `of`: [`&Pattern`](pattern.md)

**Returns** `Option<Arc<S>>`

### dice

```rust
fn dice(&mut self) -> Mut<'_, Dice>
```

The chance of the whole game, with more than the functions here:
`me.dice().shuffle(&mut cards)`.

**Returns** [`Mut<'_, Dice>`](dice.md)

### set_seed

```rust
fn set_seed(&mut self, seed: u64)
```

Lets chance go the same way every time, such as for the same level again.

**Parameters**

- `seed`: `u64`

### random

```rust
fn random(&mut self) -> f32
```

Any number from 0 up to, but not, 1.

**Returns** `f32`

### random_in

```rust
fn random_in(&mut self, range: RangeInclusive<f32>) -> f32
```

Any number in a range, as in `me.random_in(0.5..=2.0)`.

**Parameters**

- `range`: `RangeInclusive<f32>`

**Returns** `f32`

### random_whole

```rust
fn random_whole(&mut self, range: RangeInclusive<i32>) -> i32
```

Any whole number in a range, with both ends: `me.random_whole(1..=6)` is a dice.

**Parameters**

- `range`: `RangeInclusive<i32>`

**Returns** `i32`

### chance

```rust
fn chance(&mut self, part: f32) -> bool
```

Whether something happens that does so in this part of all cases, from 0 to 1.

**Parameters**

- `part`: `f32`

**Returns** `bool`

### pick

```rust
fn pick<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T>
```

Any of several things. Nothing if there are none.

**Parameters**

- `all`: `&'a [T]`

**Returns** `Option<&'a T>`

### random_way

```rust
fn random_way(&mut self) -> Vec3
```

Any direction, with a length of 1.

**Returns** `Vec3`

### has_tag

```rust
fn has_tag(&self, tag: &str) -> bool
```

Whether it has a word in its part **Tags**, as in `me.other(hit).has_tag("enemy")`.

**Parameters**

- `tag`: `&str`

**Returns** `bool`

### tagged

```rust
fn tagged(&self, tag: &str) -> Vec<Entity>
```

All objects with a word in their part **Tags**. It does not look at any others, so it is
quick.

**Parameters**

- `tag`: `&str`

**Returns** `Vec<Entity>`

### nearest_tagged

```rust
fn nearest_tagged(&self, tag: &str, reach: f32) -> Option<Entity>
```

The nearest other object with a word, up to a distance.

**Parameters**

- `tag`: `&str`
- `reach`: `f32`

**Returns** `Option<Entity>`

### add_tag

```rust
fn add_tag(&mut self, tag: &str)
```

Gives it one more word, while the game runs.

**Parameters**

- `tag`: `&str`

### remove_tag

```rust
fn remove_tag(&mut self, tag: &str)
```

Takes a word away.

**Parameters**

- `tag`: `&str`

### bearer

```rust
fn bearer<S: Script>(&self) -> Option<Entity>
```

Who has a kind of script: the object itself, or the nearest one that it is inside of. A
shot meets the shield of a knight, and `me.other(shield).bearer::<Knight>()` is the
knight.

**Returns** `Option<Entity>`

### all_inside

```rust
fn all_inside<S: Script>(&self) -> Vec<Entity>
```

All objects with a kind of script inside of it, however deep, and itself if it has one.

**Returns** `Vec<Entity>`

### all_near

```rust
fn all_near<S: Script>(&mut self, reach: f32) -> Vec<Entity>
```

All other objects with a kind of script up to a distance, the nearest first. It looks at
all of them, as [`nearest`](me.md#nearest).

**Parameters**

- `reach`: `f32`

**Returns** `Vec<Entity>`

### ask

```rust
fn ask<S: Script, R>(&mut self, ask: impl FnOnce(&mut S, &mut Me<'_>) -> R) -> Option<R>
```

Lets a script of the object do something now, and gives back what that gives. Nothing if it
has no such script, or if that script is in the middle of something, as the one that asks
is.

```rust
script! {
    /// Can be opened.
    pub struct Lock {
        key: String = "gold".into(),
    }
}

impl Script for Lock {}

impl Lock {
    fn open(&mut self, me: &mut Me, key: &str) -> bool {
        let fits = key == self.key;
        if fits {
            me.destroy();
        }
        fits
    }
}

fn try_key(me: &mut Me, door: Entity) -> bool {
    let mut door = me.other(door);
    door.ask(|lock: &mut Lock, me| lock.open(me, "gold")) == Some(true)
}
```

[`send`](me.md#send) is for those who need not know which script it is. To only look at a
field, there is [`script`](me.md#script).

**Parameters**

- `ask`: [`impl FnOnce(&mut S, &mut Me<'_>) -> R`](me.md)

**Returns** `Option<R>`

### create

```rust
fn create(&mut self, name: &str, position: Vec3) -> Entity
```

Puts a new object with nothing on it into the world. [`add`](me.md#add) and
[`add_part`](me.md#add_part) give it what it needs. For something with many parts, make
it in the editor and use [`spawn_pattern`](me.md#spawn_pattern).

**Parameters**

- `name`: `&str`
- `position`: `Vec3`

**Returns** `Entity`

### add

```rust
fn add<S: Script>(&mut self) -> bool
```

Puts a script on the object, with its usual settings. False if it has one already.
[`script`](me.md#script) then reaches its fields, before it starts.

**Returns** `bool`

### add_part

```rust
fn add_part(&mut self, part: &str) -> bool
```

Gives the object a part with its usual settings, such as `"light"`, for
[`set`](me.md#set). False if it has one already.

**Parameters**

- `part`: `&str`

**Returns** `bool`

### save_game

```rust
fn save_game(&mut self, name: &str, about: &str)
```

Saves the whole game under a name, once all scripts have run: the scene, which objects are
gone, where the others are, those that were made, their parts, and of each script all
settings and the fields with `#[saved]`. `about` is for the list of
[`saved_games`](me.md#saved_games), such as "Chapter 3".

```rust
use ae_script::{Me, Script, script};

script! {
    /// Gives its gold once.
    pub struct Chest {
        /// How much is in it.
        gold: u32 = 10,
        #[saved]
        is_open: bool,
    }
}

impl Script for Chest {
    fn on_mouse_click(&mut self, me: &mut Me) {
        if !self.is_open {
            self.is_open = true;
            me.save_game("Slot 1", "The chest is open");
        }
    }
}
```

The file is written in the background and replaced as a whole. Everybody who listens to
[`GameSaved`](gamesaved.md) is told.

**Parameters**

- `name`: `&str`
- `about`: `&str`

### load_game

```rust
fn load_game(&mut self, name: &str)
```

Goes on with a saved game, once all scripts have run. All scripts begin anew, with the
values that were saved: [`is_resumed`](me.md#is_resumed) tells their `start` about it.
If the game cannot be used, the console explains it, and nothing else happens.

**Parameters**

- `name`: `&str`

### saved_games

```rust
fn saved_games(&mut self) -> Vec<SavedGame>
```

All games that were saved, the newest first. It looks at the disk, so do it when a menu
opens and not in every frame.

**Returns** [`Vec<SavedGame>`](savedgame.md)

### delete_game

```rust
fn delete_game(&mut self, name: &str) -> bool
```

Deletes a saved game for good. False if there is none.

**Parameters**

- `name`: `&str`

**Returns** `bool`

### new_game

```rust
fn new_game(&mut self, scene: &str)
```

Begins a new game with a scene: nothing is [remembered](me.md#remembered) any more, and
what was [kept](me.md#keep) goes too.

**Parameters**

- `scene`: `&str`

### is_resumed

```rust
fn is_resumed(&self) -> bool
```

Whether the object was there already when the game was saved that goes on now. Then it has
what it needs, and its `start` must not give it once more:

```rust
if !me.is_resumed() {
    me.spawn("Guard", me.position());
}
```

**Returns** `bool`

### remember

```rust
fn remember<T: Serialize + ?Sized>(&mut self, key: &str, value: &T)
```

Remembers a value in all scenes of this game, such as the chapter or what was said to whom.
It is in [saved games](me.md#save_game). For what belongs to the player and not to one
game, such as how loud it is, use [`save`](me.md#save).

**Parameters**

- `key`: `&str`
- `value`: `&T`

### remembered

```rust
fn remembered<T: DeserializeOwned>(&self, key: &str) -> Option<T>
```

What this game [remembers](me.md#remember) under a name. Nothing if there is none, or if
it is something else than what is asked for.

**Parameters**

- `key`: `&str`

**Returns** `Option<T>`

### of

```rust
fn of(world: &'w mut World, entity: Entity) -> Self
```

An object as a script in a tick has it, for gems and tests that come from outside.

**Parameters**

- `world`: `&'w mut World`
- `entity`: `Entity`

**Returns** `Self`

### entity

```rust
fn entity(&self) -> Entity
```

The object.

**Returns** `Entity`

### other

```rust
fn other(&mut self, entity: Entity) -> Me<'_>
```

Another object, to do the same things with it.

**Parameters**

- `entity`: `Entity`

**Returns** [`Me<'_>`](me.md)

### is_there

```rust
fn is_there(&self) -> bool
```

Whether the object is still there.

**Returns** `bool`

### name

```rust
fn name(&self) -> &str
```

Its name in the scene.

**Returns** `&str`

### print

```rust
fn print(&self, text: impl Display)
```

Writes a line into the log, with the name of the object. The editor shows it.

**Parameters**

- `text`: `impl Display`

### delta

```rust
fn delta(&self) -> f32
```

Seconds since the last frame, or the length of a tick in
[`fixed_update`](script.md#fixed_update). Multiply speeds with it.

**Returns** `f32`

### time

```rust
fn time(&self) -> f64
```

Seconds that the game has run.

**Returns** `f64`

### real_delta

```rust
fn real_delta(&self) -> f32
```

Seconds since the last frame as a clock shows them, also while the game is paused. For
menus.

**Returns** `f32`

### game_speed

```rust
fn game_speed(&self) -> f32
```

How fast the time of the game goes. 1 is as usual.

**Returns** `f32`

### set_game_speed

```rust
fn set_game_speed(&mut self, speed: f32)
```

Lets the whole game go slower or faster, up to 10. With 0 it is paused: there are no
ticks, and only [`update`](script.md#update) and [`late_update`](script.md#late_update) go
on.

**Parameters**

- `speed`: `f32`

### place

```rust
fn place(&self) -> Position
```

Where it is, exact at any distance.

**Returns** [`Position`](../ae-world/position.md)

### set_place

```rust
fn set_place(&mut self, place: Position)
```

Puts it somewhere. A place that is not finite is ignored.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)

### position

```rust
fn position(&self) -> Vec3
```

Where it is, in metres from the middle of the world.

**Returns** `Vec3`

### set_position

```rust
fn set_position(&mut self, position: Vec3)
```

Puts it somewhere, in metres from the middle of the world.

**Parameters**

- `position`: `Vec3`

### walk

```rust
fn walk(&mut self, way: Vec3)
```

Moves it along the axes of the world.

**Parameters**

- `way`: `Vec3`

### walk_ahead

```rust
fn walk_ahead(&mut self, way: Vec3)
```

Moves it along its own axes: x is to its right, y is up, and -z is ahead.

**Parameters**

- `way`: `Vec3`

### rotation

```rust
fn rotation(&self) -> Quat
```

How it is turned.

**Returns** `Quat`

### set_rotation

```rust
fn set_rotation(&mut self, rotation: Quat)
```

Turns it to a direction of its own.

**Parameters**

- `rotation`: `Quat`

### turn

```rust
fn turn(&mut self, degrees: Vec3)
```

Turns it further, by degrees around the x, y and z axes of the world.

**Parameters**

- `degrees`: `Vec3`

### turn_own

```rust
fn turn_own(&mut self, degrees: Vec3)
```

Turns it further, by degrees around its own x, y and z axes.

**Parameters**

- `degrees`: `Vec3`

### look_at

```rust
fn look_at(&mut self, target: Vec3)
```

Turns its front to a place, with its head up.

**Parameters**

- `target`: `Vec3`

### move_towards

```rust
fn move_towards(&mut self, place: Vec3, step: f32) -> bool
```

Moves it towards a place by at most `step` metres. Says whether it is there.

**Parameters**

- `place`: `Vec3`
- `step`: `f32`

**Returns** `bool`

### turn_towards

```rust
fn turn_towards(&mut self, place: Vec3, degrees: f32)
```

Turns its front towards a place by at most so many degrees, with its head up.

**Parameters**

- `place`: `Vec3`
- `degrees`: `f32`

### distance_to

```rust
fn distance_to(&self, other: Entity) -> f32
```

How far another object is away.

**Parameters**

- `other`: `Entity`

**Returns** `f32`

### forward

```rust
fn forward(&self) -> Vec3
```

The direction of its front.

**Returns** `Vec3`

### right

```rust
fn right(&self) -> Vec3
```

The direction to its right.

**Returns** `Vec3`

### scale

```rust
fn scale(&self) -> Vec3
```

How large it is along its own axes.

**Returns** `Vec3`

### set_scale

```rust
fn set_scale(&mut self, scale: Vec3)
```

Makes it larger or smaller.

**Parameters**

- `scale`: `Vec3`

### input

```rust
fn input(&self) -> &Input
```

Keys, the mouse and gamepads. Keys that were just pressed belong into
[`update`](script.md#update), as there can be frames without a tick.

**Returns** [`&Input`](../ae-input/input.md)

### key

```rust
fn key(&self, key: KeyCode) -> bool
```

Whether a key is held.

**Parameters**

- `key`: [`KeyCode`](../ae-input/keycode.md)

**Returns** `bool`

### key_pressed

```rust
fn key_pressed(&self, key: KeyCode) -> bool
```

Whether a key was pressed in this frame.

**Parameters**

- `key`: [`KeyCode`](../ae-input/keycode.md)

**Returns** `bool`

### key_released

```rust
fn key_released(&self, key: KeyCode) -> bool
```

Whether a key was let go in this frame.

**Parameters**

- `key`: [`KeyCode`](../ae-input/keycode.md)

**Returns** `bool`

### axis

```rust
fn axis(&self, less: KeyCode, more: KeyCode) -> f32
```

-1 while the first key is held, 1 while the second is, and 0 for none or both.

**Parameters**

- `less`: [`KeyCode`](../ae-input/keycode.md)
- `more`: [`KeyCode`](../ae-input/keycode.md)

**Returns** `f32`

### lock_pointer

```rust
fn lock_pointer(&mut self, locked: bool)
```

Hides the pointer of the mouse and holds it in the middle, for games in the first person,
or gives it back, for menus. The player can always get it back by going to another
window, and in the editor with Escape.

**Parameters**

- `locked`: `bool`

### is_pointer_locked

```rust
fn is_pointer_locked(&self) -> bool
```

Whether the pointer is locked now. [`pointer_ray`](me.md#pointer_ray) then goes through
the middle of the picture.

**Returns** `bool`

### look_input

```rust
fn look_input(&self) -> Vec3
```

How far the player looks around in this frame, in degrees: x to the right and y up. With
the mouse while the pointer is [locked](me.md#lock_pointer), or the right stick of a
gamepad. For [`update`](script.md#update).

**Returns** `Vec3`

### from_camera

```rust
fn from_camera(&mut self, way: Vec3) -> Vec3
```

A way as the player sees it, as one on level ground: with [`steer`](me.md#steer), up on
the screen is away from the camera.

**Parameters**

- `way`: `Vec3`

**Returns** `Vec3`

### camera

```rust
fn camera(&mut self) -> Option<Entity>
```

The object with the camera through which the player sees.

**Returns** `Option<Entity>`

### pointer_ray

```rust
fn pointer_ray(&mut self) -> Option<(Position, Vec3)>
```

From the camera through the pointer: where it begins, and its direction. Nothing if the
pointer is not over the picture, or if a button or a panel is under it.

**Returns** [`Option<(Position, Vec3)>`](../ae-world/position.md)

### button_pressed

```rust
fn button_pressed(&self, button: MouseButton) -> bool
```

Whether a mouse button was pressed in this frame. Not if that was on a button or a panel
of the interface; [`input`](me.md#input) also knows about those.

**Parameters**

- `button`: [`MouseButton`](../ae-input/mousebutton.md)

**Returns** `bool`

### button_released

```rust
fn button_released(&self, button: MouseButton) -> bool
```

Whether a mouse button was let go in this frame.

**Parameters**

- `button`: [`MouseButton`](../ae-input/mousebutton.md)

**Returns** `bool`

### button

```rust
fn button(&self, button: MouseButton) -> bool
```

Whether a mouse button is held.

**Parameters**

- `button`: [`MouseButton`](../ae-input/mousebutton.md)

**Returns** `bool`

### find

```rust
fn find(&mut self, name: &str) -> Option<Entity>
```

The first object with a name. It looks at all of them, so do it in
[`start`](script.md#start) and keep what it finds.

**Parameters**

- `name`: `&str`

**Returns** `Option<Entity>`

### find_all

```rust
fn find_all(&mut self, name: &str) -> Vec<Entity>
```

All objects with a name.

**Parameters**

- `name`: `&str`

**Returns** `Vec<Entity>`

### all

```rust
fn all<S: Script>(&mut self) -> Vec<Entity>
```

All objects with a kind of script, as in `me.all::<Monster>()`.

**Returns** `Vec<Entity>`

### nearest

```rust
fn nearest<S: Script>(&mut self, reach: f32) -> Option<Entity>
```

The nearest other object with a kind of script, up to a distance. It looks at all of
them, so with thousands, do it from [`every`](me.md#every) and not in each tick.

**Parameters**

- `reach`: `f32`

**Returns** `Option<Entity>`

### parent

```rust
fn parent(&self) -> Option<Entity>
```

What it is directly inside of.

**Returns** `Option<Entity>`

### children

```rust
fn children(&self) -> Vec<Entity>
```

What is directly inside of it.

**Returns** `Vec<Entity>`

### child

```rust
fn child(&self, name: &str) -> Option<Entity>
```

Something with a name inside of it, however deep.

**Parameters**

- `name`: `&str`

**Returns** `Option<Entity>`

### set_parent

```rust
fn set_parent(&mut self, parent: Option<Entity>) -> bool
```

Puts it into another object, or takes it out with `None`. It stays where it is, and from
then on moves along, like something that is picked up. False if it would be inside of
itself. What is moved by physics does not follow.

**Parameters**

- `parent`: `Option<Entity>`

**Returns** `bool`

### hide

```rust
fn hide(&mut self)
```

Does not draw it and what is inside of it for now. Everything else goes on: it can still
be touched, and its scripts run.

### show

```rust
fn show(&mut self)
```

Draws it again, with everything inside of it.

### is_hidden

```rust
fn is_hidden(&self) -> bool
```

Whether it is hidden.

**Returns** `bool`

### set

```rust
fn set(&mut self, part: &str, key: &str, value: impl Into<Value>) -> bool
```

Changes anything that the inspector shows, while the game runs. Parts and settings have
the keys that are listed in the manual: `me.set("light", "strength", 5.0)`, or
`me.set("shape", "color", Hue::hex(0xFF0000))`. The scene stays as it is.

False if it has no such part or setting. The own fields of a script are changed directly.

**Parameters**

- `part`: `&str`
- `key`: `&str`
- `value`: [`impl Into<Value>`](../ae-scene/value.md)

**Returns** `bool`

### setting

```rust
fn setting<F: Field>(&self, part: &str, key: &str) -> Option<F>
```

What a setting is now, as in `me.setting::<f32>("light", "strength")`.

**Parameters**

- `part`: `&str`
- `key`: `&str`

**Returns** `Option<F>`

### set_running

```rust
fn set_running<S: Script>(&mut self, runs: bool)
```

Lets the updates of a script on the object rest, or go on. It keeps all that it knows:
`me.other(guard).set_running::<Guard>(false)`. It happens once the script that asks has done
what it does now, and is told with [`on_disable`](script.md#on_disable) and
[`on_enable`](script.md#on_enable).

`update`, `late_update`, `fixed_update`, `crowd_update` and `on_sketch` rest. Touches,
messages, timers and all else still reach it, so it can wake itself:
`me.after(3.0, |_: &mut Self, me| me.set_running::<Self>(true))`.

**Parameters**

- `runs`: `bool`

### is_running

```rust
fn is_running<S: Script>(&self) -> bool
```

Whether the object has a script of this kind that does not [rest](me.md#set_running).

**Returns** `bool`

### position_of

```rust
fn position_of(&self, other: Entity) -> Option<Vec3>
```

Where another object is, in metres from the middle of the world. Nothing if it is gone.

**Parameters**

- `other`: `Entity`

**Returns** `Option<Vec3>`

### turn_off

```rust
fn turn_off(&mut self, part: &str)
```

Takes a part away until it is [turned on](me.md#turn_on) again, once the script has done
what it does now. A script has the name of its type: `me.turn_off("Chaser")`.

**Parameters**

- `part`: `&str`

### turn_on

```rust
fn turn_on(&mut self, part: &str)
```

Gives back a part that was turned off, as it was set. A script begins anew. To only let
one rest, use [`set_running`](me.md#set_running).

**Parameters**

- `part`: `&str`

### quit

```rust
fn quit(&mut self)
```

Ends the game. In the editor, it stops.

### target

```rust
fn target(&self, target: Target) -> Option<Entity>
```

The object that was chosen in the editor for a field. Nothing if there is none or it is
gone.

**Parameters**

- `target`: [`Target`](target.md)

**Returns** `Option<Entity>`

### spawn

```rust
fn spawn(&mut self, name: &str, position: Vec3) -> Option<Entity>
```

Puts another one of an object of the scene into the world, with everything inside of
it, at a place. The object can be turned off in the scene, so that it is only a pattern.

**Parameters**

- `name`: `&str`
- `position`: `Vec3`

**Returns** `Option<Entity>`

### spawn_target

```rust
fn spawn_target(&mut self, target: Target, position: Vec3) -> Option<Entity>
```

The same with an object that was chosen in the editor for a field.

**Parameters**

- `target`: [`Target`](target.md)
- `position`: `Vec3`

**Returns** `Option<Entity>`

### spawn_pattern

```rust
fn spawn_pattern(&mut self, pattern: &Pattern, position: Vec3) -> Option<Entity>
```

Makes a new one of an object that has a file of its own, at a place. It stands as it does
in that file. Nothing if none was chosen, or if the file cannot be used.

**Parameters**

- `pattern`: [`&Pattern`](pattern.md)
- `position`: `Vec3`

**Returns** `Option<Entity>`

### destroy

```rust
fn destroy(&mut self)
```

Takes the object out of the world, with everything inside of it, once the script has
done what it does now.

### get

```rust
fn get<C: Component>(&self) -> Option<&C>
```

A component of the object.

**Returns** `Option<&C>`

### get_mut

```rust
fn get_mut<C: Component<Mutability = Mutable>>(&mut self) -> Option<Mut<'_, C>>
```

A component of the object, to change it.

**Returns** `Option<Mut<'_, C>>`

### insert

```rust
fn insert(&mut self, bundle: impl Bundle)
```

Gives the object a component.

**Parameters**

- `bundle`: `impl Bundle`

### script

```rust
fn script<S: Script>(&mut self) -> Option<&mut S>
```

Another script on the object. A script cannot reach itself in this way while it runs.

**Returns** `Option<&mut S>`

### resource

```rust
fn resource<R: Resource>(&self) -> Option<&R>
```

Something that there is only one of in the world, such as a list of scores.

**Returns** `Option<&R>`

### peek

```rust
fn peek(&self) -> &World
```

The whole world, only to look at it.

**Returns** `&World`

### is_tick

```rust
fn is_tick(&self) -> bool
```

Whether it is asked in a tick, and not in a frame.

**Returns** `bool`

### world

```rust
fn world(&mut self) -> &mut World
```

The whole world, for everything that is not here.

**Returns** `&mut World`

### listen

```rust
fn listen<S: Script, M: Send + Sync + 'static>(
    &mut self,
    hear: impl Fn(&mut S, &mut Me<'_>, &M) + Send + Sync + 'static,
)
```

Hears everything of a type that is said to the object, from now on. Do it in
[`start`](script.md#start). Any type of your own can be a message.

```rust
use ae_script::{Me, Script, script};

/// Something hurts.
pub struct Damage(pub f32);

script! {
    /// Can be hurt.
    pub struct Health {
        /// How much it stands.
        #[range(1.0..=1000.0)]
        life: f32 = 100.0,
    }
}

impl Health {
    fn hurt(&mut self, me: &mut Me, damage: &Damage) {
        self.life -= damage.0;
        if self.life <= 0.0 {
            me.destroy();
        }
    }
}

impl Script for Health {
    fn start(&mut self, me: &mut Me) {
        me.listen(Self::hurt);
    }
}
```

Another script says `me.send(enemy, Damage(10.0))`, and need not know who listens.

**Parameters**

- `hear`: [`impl Fn(&mut S, &mut Me<'_>, &M) + Send + Sync + 'static`](me.md)

### send

```rust
fn send<M: Send + Sync + 'static>(&mut self, to: Entity, message: M)
```

Says something to all scripts of an object that [listen](me.md#listen) to it. They hear
it in the same step, once all scripts have run.

**Parameters**

- `to`: `Entity`
- `message`: `M`

### send_all

```rust
fn send_all<M: Send + Sync + 'static>(&mut self, message: M)
```

Says something to everybody who listens to it, such as that the game is won.

**Parameters**

- `message`: `M`

### note

```rust
fn note(&self, name: &str, text: impl Display)
```

Says something about this object, such as `me.note("fear", self.fear)`. The editor shows
the last of each name while the game runs and the object is selected.

**Parameters**

- `name`: `&str`
- `text`: `impl Display`

### open_scene

```rust
fn open_scene(&mut self, path: &str)
```

Shows another scene of the project, such as `"scenes/cave.ascene"`, once all scripts have
run. Everything of this one goes that is not [kept](me.md#keep), and the game has its
usual speed. If it is still being [read](me.md#load_scene), it opens when that is done.

**Parameters**

- `path`: `&str`

### restart_scene

```rust
fn restart_scene(&mut self)
```

Begins the scene from its start.

### scene

```rust
fn scene(&self) -> &str
```

The path of the scene that was opened last. Empty if it is not known, as in a test.

**Returns** `&str`

### load_scene

```rust
fn load_scene(&mut self, path: &str)
```

Reads another scene of the project with its models while the game goes on, so that
[`open_scene`](me.md#open_scene) or [`add_scene`](me.md#add_scene) need not wait for the
disk. In [steps](me.md#steps), `it.load_scene(path).await` also waits for it.

**Parameters**

- `path`: `&str`

### scene_loaded

```rust
fn scene_loaded(&self, path: &str) -> Option<f32>
```

How much of a scene was read since [`load_scene`](me.md#load_scene), from 0 to 1, for a
bar. Nothing if nobody has asked for it, if it was opened since then, or if it cannot be
used.

**Parameters**

- `path`: `&str`

**Returns** `Option<f32>`

### add_scene

```rust
fn add_scene(&mut self, path: &str, position: Vec3) -> Option<Entity>
```

Puts another scene into this one, with its middle at a place: a house of which one goes
into the rooms, or the next piece of a world. Its cameras and suns are left out.

What it gives stands for all of it: `me.other(cave).destroy()` takes everything away that
came with it. Nothing if the scene cannot be used.

**Parameters**

- `path`: `&str`
- `position`: `Vec3`

**Returns** `Option<Entity>`

### keep

```rust
fn keep(&mut self) -> bool
```

Lets the object stay when another scene is opened, with everything inside of it, such as
the hero with all that they carry, or music.

The first scene has it again when somebody comes back there. So there is only one of each
name: if another one is kept already, this one is destroyed, and the answer is false.

```rust
use ae_script::{Me, SceneOpened, Script, script};

script! {
    /// Counts the rooms that were seen.
    pub struct Journey {
        rooms: u32,
    }
}

impl Script for Journey {
    fn start(&mut self, me: &mut Me) {
        if me.keep() {
            me.listen(|own: &mut Self, _, _: &SceneOpened| own.rooms += 1);
        }
    }
}
```

**Returns** `bool`

### is_selected

```rust
fn is_selected(&self) -> bool
```

Whether it is selected in the editor, for lines that would be too many on all objects:
`if me.is_selected()` in [`on_sketch`](script.md#on_sketch). Never in a game.

**Returns** `bool`

### draw_line

```rust
fn draw_line(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32)
```

Draws a line that the editor shows over the running game, for so many seconds, or only
now with 0. To see what a script does; players never see it.

**Parameters**

- `from`: `Vec3`
- `to`: `Vec3`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_ball

```rust
fn draw_ball(&self, middle: Vec3, radius: f32, color: Hue, seconds: f32)
```

Draws a ball of lines, as [`draw_line`](me.md#draw_line) does.

**Parameters**

- `middle`: `Vec3`
- `radius`: `f32`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_box

```rust
fn draw_box(&self, middle: Vec3, turn: Quat, size: Vec3, color: Hue, seconds: f32)
```

Draws the edges of a box with a middle, a turn and a size.

**Parameters**

- `middle`: `Vec3`
- `turn`: `Quat`
- `size`: `Vec3`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_arrow

```rust
fn draw_arrow(&self, from: Vec3, to: Vec3, color: Hue, seconds: f32)
```

Draws an arrow, such as for a speed.

**Parameters**

- `from`: `Vec3`
- `to`: `Vec3`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### draw_path

```rust
fn draw_path(&self, places: &[Vec3], color: Hue, seconds: f32)
```

Draws lines from each place to the next, such as for a way.

**Parameters**

- `places`: `&[Vec3]`
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`

### steps

```rust
fn steps<S: Script, F: Future<Output = ()> + Send + 'static>(
    &mut self,
    steps: impl FnOnce(Steps<S>) -> F,
) -> Timer
```

Does one thing after the other, with time in between. The steps are ordinary Rust, with
loops and conditions, in which every wait has an `.await` behind it. They begin once the
script has done what it does now, and end when the script goes.

```rust
use ae_script::{Me, Script, Steps, ease, script};
use ae_world::glam::Vec3;

script! {
    /// Opens three times, and lets everybody through.
    pub struct Gate {
        /// How high it goes.
        height: f32 = 3.0,
        closed: Vec3,
    }
}

impl Script for Gate {
    fn start(&mut self, me: &mut Me) {
        self.closed = me.position();
        me.steps(|it: Steps<Self>| async move {
            for _ in 0..3 {
                it.wait(2.0).await;
                it.over(1.0, |gate, me, part| {
                    me.set_position(gate.closed + Vec3::Y * gate.height * ease(part));
                })
                .await;
                it.wait(5.0).await;
                it.act(|gate, me| me.set_position(gate.closed)).await;
            }
        });
    }
}
```

The [`Timer`](timer.md) stops them with [`cancel`](me.md#cancel), and
[`is_waiting`](me.md#is_waiting) says whether they still go on.

**Parameters**

- `steps`: [`impl FnOnce(Steps<S>) -> F`](steps.md)

**Returns** [`Timer`](timer.md)

### save

```rust
fn save<T: Serialize + ?Sized>(&mut self, key: &str, value: &T)
```

Keeps a value until the next time that the game runs: numbers, texts, lists, and types of
your own that have `serde::Serialize`.

```rust
let best: u32 = me.saved("best").unwrap_or(0);
if points > best {
    me.save("best", &points);
}
```

The player can change the file, so do not trust it where others would suffer.

**Parameters**

- `key`: `&str`
- `value`: `&T`

### saved

```rust
fn saved<T: DeserializeOwned>(&mut self, key: &str) -> Option<T>
```

What was kept under a name. Nothing if there is none, or if it is something else than
what is asked for.

**Parameters**

- `key`: `&str`

**Returns** `Option<T>`

### forget

```rust
fn forget(&mut self, key: &str)
```

Forgets what was kept under a name.

**Parameters**

- `key`: `&str`

### after

```rust
fn after<S: Script>(
    &mut self,
    seconds: f32,
    act: impl FnOnce(&mut S, &mut Me<'_>) + Send + Sync + 'static,
) -> Timer
```

Does something once, after some seconds, in a tick. It does not happen if the object or
the script is gone by then.

```rust
use ae_script::{Me, Script, script};

script! {
    /// Falls apart.
    pub struct Bomb {
        /// Until it does.
        #[unit("s")]
        delay: f32 = 3.0,
    }
}

impl Bomb {
    fn explode(&mut self, me: &mut Me) {
        me.destroy();
    }
}

impl Script for Bomb {
    fn start(&mut self, me: &mut Me) {
        me.after(self.delay, Self::explode);
        me.after(1.0, |bomb: &mut Self, _| bomb.delay = 0.0);
    }
}
```

**Parameters**

- `seconds`: `f32`
- `act`: [`impl FnOnce(&mut S, &mut Me<'_>) + Send + Sync + 'static`](me.md)

**Returns** [`Timer`](timer.md)

### every

```rust
fn every<S: Script>(
    &mut self,
    seconds: f32,
    act: impl FnMut(&mut S, &mut Me<'_>) + Send + Sync + 'static,
) -> Timer
```

Does something again and again, the first time after `seconds`. At most once in a tick.

**Parameters**

- `seconds`: `f32`
- `act`: [`impl FnMut(&mut S, &mut Me<'_>) + Send + Sync + 'static`](me.md)

**Returns** [`Timer`](timer.md)

### over

```rust
fn over<S: Script>(
    &mut self,
    seconds: f32,
    act: impl FnMut(&mut S, &mut Me<'_>, f32) + Send + Sync + 'static,
) -> Timer
```

Does something in every frame for some seconds, such as fading or opening. It is told how
much of the time has passed, from 0 to 1, and the last time it is exactly 1.

```rust
me.over(0.5, |door: &mut Self, me, part| {
    me.set_position(door.closed.lerp(door.open, ease(part)));
});
```

**Parameters**

- `seconds`: `f32`
- `act`: [`impl FnMut(&mut S, &mut Me<'_>, f32) + Send + Sync + 'static`](me.md)

**Returns** [`Timer`](timer.md)

### cancel

```rust
fn cancel(&mut self, timer: Timer)
```

Lets something not happen, or stops it.

**Parameters**

- `timer`: [`Timer`](timer.md)

### cancel_all

```rust
fn cancel_all<S: Script>(&mut self)
```

Stops everything that a script on the object wanted to do later: `me.cancel_all::<Self>()`.

### is_waiting

```rust
fn is_waiting(&self, timer: Timer) -> bool
```

Whether something will still happen.

**Parameters**

- `timer`: [`Timer`](timer.md)

**Returns** `bool`
