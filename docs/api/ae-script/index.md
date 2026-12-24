---
title: "ae-script"
description: "Scripts of Astra Engine: Rust types that give single objects of a scene their behaviour."
source: "crates/ae-script"
generated: true
---

# ae-script

In games it is `astra_engine::script`.

Scripts: behaviour that is put on single objects of a scene, in ordinary Rust.

## Owns

The [`Script`](script.md) trait with its times, [`Me`](me.md), through which a script reaches its object and
the world, and the [`script!`](index.md#script) macro, which shows fields of a script in the editor.

## Does not own

Compiling scripts and starting them again, which is the editor's.

## Writing one

```rust
use ae_app::App;
use ae_script::{AddScript, Me, Script, script};

script! {
    /// Goes up and down.
    pub struct Floats {
        /// How far it goes.
        #[range(0.0..=10.0)]
        #[unit("m")]
        height: f32 = 0.5,
        // Without a value it is the script's own business, and the editor does not show it.
        start: f32,
    }
}

impl Script for Floats {
    fn start(&mut self, me: &mut Me) {
        self.start = me.position().y;
    }

    fn update(&mut self, me: &mut Me) {
        let mut at = me.position();
        at.y = self.start + me.time().sin() as f32 * self.height;
        me.set_position(at);
    }
}

App::new().add_script::<Floats>();
```

## When to write a system instead

A script is asked one object at a time, and can do anything in the world while it is. That
is easy to write, and costs about as much as a function call and a few look-ups. For
thousands of equal things there is [`Script::crowd_update`](script.md#crowd_update), which uses all cores. A system
is faster still, as it goes through memory in order.

## Limits

A kind of script without an `update` is not asked in every frame, and
one without another function not again for that either. So one that gets its first by hot
patching has to be started again.

## Structs

| Name | What it is |
|---|---|
| [`Answers`](answers.md) | The part of [`Update`](../ae-app/update.md) in which scripts are told about [`Signals`](signals.md), before their `update`. |
| [`Bumps`](bumps.md) | What characters walk against in this tick. |
| [`Collision`](collision.md) | What an object has met. |
| [`Control`](control.md) | Something that the player can do, and what it is done with. |
| [`Controls`](controls.md) | The controls of the game, and those that the player has chosen instead. |
| [`Edited`](edited.md) | The object whose script is set up in the editor, for [`Script::on_edit`](script.md#on_edit). |
| [`Hue`](hue.md) | A colour that is chosen in the editor: red, green and blue from 0 to 1, as people write them. |
| [`Late`](late.md) | The part of [`Update`](../ae-app/update.md) for scripts that need to see where everything is in this frame, such as cameras. |
| [`Me`](me.md) | The object that a script is on, and through it the whole world. |
| [`Meetings`](meetings.md) | Who is told what in this tick. |
| [`ModelPath`](modelpath.md) | A model of the project, which is chosen in the editor. |
| [`Notes`](notes.md) | What objects say about themselves with [`Me::note`](me.md#note). |
| [`One`](one.md) | One of many scripts that run at the same time, in [`Script::crowd_update`](script.md#crowd_update). |
| [`Pattern`](pattern.md) | An object with a file of its own, which is chosen in the editor, for [`Me::spawn_pattern`](me.md#spawn_pattern). |
| [`Pointed`](pointed.md) | What is under the pointer: the nearest thing with a collider. |
| [`Reactions`](reactions.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which scripts are told about [`Meetings`](meetings.md). |
| [`Saves`](saves.md) | What [`Me::save`](me.md#save) has kept, and the file in which it is. |
| [`ScenePath`](scenepath.md) | A scene of the project, which is chosen in the editor, for [`Me::open_scene`](me.md#open_scene). |
| [`Scripts`](scripts.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) and [`Update`](../ae-app/update.md) in which scripts run. |
| [`Signals`](signals.md) | What the player has done in this frame, and with which entity. |
| [`Sketch`](sketch.md) | The lines that scripts have drawn. |
| [`SketchLine`](sketchline.md) | A line in the world. |
| [`States`](states.md) | Which state it is in. |
| [`Target`](target.md) | Another object of the scene, which is chosen in the editor. |
| [`Timer`](timer.md) | Something that a script does later. |
| [`Touching`](touching.md) | Everything that touches now. |
| [`Waits`](waits.md) | On an object whose scripts wait, whatever they are, as in a film. |

## Enums

| Name | What it is |
|---|---|
| [`Meeting`](meeting.md) | Something that scripts on an object are told. |
| [`Press`](press.md) | Something that a player can press or push. |
| [`Signal`](signal.md) | What the player has done with something of the interface of a game. |
| [`Stick`](stick.md) | A stick and the direction in which it is pushed. |

## Traits

| Name | What it is |
|---|---|
| [`AddScript`](addscript.md) | Adds scripts to an application. |
| [`Field`](field.md) | A type that a field in the editor can have: `f32`, `i32`, `u32`, `bool`, `String`, `Vec3`, [`Hue`](hue.md), [`Target`](target.md), [`Pattern`](pattern.md), [`ScenePath`](scenepath.md), [`ModelPath`](modelpath.md), those that [`choices!`](index.md#choices) and [`group!`](index.md#group) declare, and a `Vec` of any of them. |
| [`Fields`](fields.md) | What [`script!`](index.md#script) knows about a script. |
| [`Script`](script.md) | What an object does. |
| [`State`](state.md) | The states of a machine. |
| [`Stateful`](stateful.md) | A script with states, such as a guard who patrols, fights or flees. |
| [`StatefulOne`](statefulone.md) | The same as [`Stateful`](stateful.md) for scripts that run as a crowd, in [`crowd_update`](script.md#crowd_update). |

## Macros

### choices

Declares a type with a few values, one of which is chosen in the editor. It is an ordinary
`enum`, and without anything else its first value is the default.

```rust
use ae_script::{Script, choices, script};

choices! {
    /// What a guard does.
    pub enum Mood {
        Asleep,
        /// Goes from place to place.
        OnPatrol,
    }
}

script! {
    /// Stands in the way.
    pub struct Guard {
        /// What it does first.
        mood: Mood = Mood::OnPatrol,
    }
}

impl Script for Guard {}
```

Scenes remember the names of the values, so renaming one sets it back to the default.

### group

Declares several settings that belong together, for fields of scripts and lists of them.

```rust
use ae_script::{Script, group, script};

group! {
    /// Something that can be found.
    pub struct Loot {
        /// What it is called.
        name: String = "Coin".into(),
        /// How often it is found.
        #[range(0.0..=1.0)]
        chance: f32 = 0.5,
    }
}

script! {
    /// Has something inside.
    pub struct Chest {
        /// What can be in it.
        loot: Vec<Loot> = vec![],
    }
}

impl Script for Chest {}
```

Every field needs a value, as in [`script!`](index.md#script).

### script

Declares a script and what can be set in the editor.

Fields with a value are shown there, with their comment as the help. The value is the
default. `#[range(..)]` and `#[unit("..")]` may stand between the comment and the name, in
this order. Fields without a value belong to the script alone and begin empty. See
[`Field`](field.md) for the types that can be shown.

The name of the type is what scenes remember, so renaming it takes it off its objects.

### states

Declares states. Those in braces belong to the one before them, and the first of them is
where it begins.

```rust
use ae_script::{State, states};

states! {
    /// What a guard does.
    pub enum Mood {
        /// Walks from place to place.
        Patrol,
        /// Has seen somebody.
        Fight {
            Chase,
            Strike,
        },
        Flee,
    }
}

assert_eq!(Mood::Strike.outer(), Some(Mood::Fight));
assert_eq!(Mood::Patrol.outer(), None);
```

## Functions

### bearer

```rust
fn bearer<S: Script>(world: &World, entity: Entity) -> Option<Entity>
```

Whoever has a kind of script: the object itself, or the nearest one that it is inside of. A
shot meets the shield of a knight, and the script is on the knight.

**Parameters**

- `world`: `&World`
- `entity`: `Entity`

**Returns** `Option<Entity>`

### ease

```rust
fn ease(part: f32) -> f32
```

Lets something that goes evenly from 0 to 1 begin and end gently.

**Parameters**

- `part`: `f32`

**Returns** `f32`

### end

```rust
fn end(world: &mut World)
```

Ends all scripts, as if the game was over. For programs that throw a world away. An
application that runs does it by itself.

**Parameters**

- `world`: `&mut World`

### note

```rust
fn note(world: &World, who: Entity, name: &str, text: impl Display)
```

Notes something about an object, if somebody watches it. For gems.

**Parameters**

- `world`: `&World`
- `who`: `Entity`
- `name`: `&str`
- `text`: `impl Display`

### pointer_ray

```rust
fn pointer_ray(world: &mut World) -> Option<(Position, Vec3)>
```

From the camera through the pointer, as [`Me::pointer_ray`](me.md#pointer_ray) gives it. For gems.

**Parameters**

- `world`: `&mut World`

**Returns** [`Option<(Position, Vec3)>`](../ae-world/position.md)

### sketch

```rust
fn sketch(
    world: &World,
    lines: impl IntoIterator<Item = [Position; 2]>,
    color: Hue,
    seconds: f32,
    is_tick: bool,
)
```

Draws lines between places, if somebody shows them. For gems that show what they do.

**Parameters**

- `world`: `&World`
- `lines`: [`impl IntoIterator<Item = [Position; 2]>`](../ae-world/position.md)
- `color`: [`Hue`](hue.md)
- `seconds`: `f32`
- `is_tick`: `bool`

### sketch_still

```rust
fn sketch_still(world: &mut World)
```

Lets all scripts draw what they show in [`on_sketch`](script.md#on_sketch) although no game runs,
in place of the lines that were there. For an editor that shows a scene.

**Parameters**

- `world`: `&mut World`

### tell

```rust
fn tell<M: Send + Sync + 'static>(world: &mut World, to: Option<Entity>, message: M)
```

Says something to the scripts of an object, or to those of all objects, for gems. Scripts
[listen](me.md#listen) to it as to what other scripts say, and hear it once the scripts have
run the next time. Nothing happens without scripts.

**Parameters**

- `world`: `&mut World`
- `to`: `Option<Entity>`
- `message`: `M`
