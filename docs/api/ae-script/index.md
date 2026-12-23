---
title: "ae-script"
description: "Scripts of Astra Engine: Rust types that give single objects of a scene their behaviour."
source: "crates/ae-script"
generated: true
---

# ae-script

In games it is `astra_engine_client::script`.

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
thousands of equal things, a system is faster, as it goes through memory in order.

## Limits

[`Script::on_destroy`](script.md#on_destroy) is not called when the whole program ends. Scripts run in clients
only, as scenes do.

## Structs

| Name | What it is |
|---|---|
| [`Collision`](collision.md) | What an object has met. |
| [`Hue`](hue.md) | A colour that is chosen in the editor: red, green and blue from 0 to 1, as people write them. |
| [`Me`](me.md) | The object that a script is on, and through it the whole world. |
| [`Meetings`](meetings.md) | Who is told what in this tick. |
| [`Reactions`](reactions.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which scripts are told about [`Meetings`](meetings.md). |
| [`Scripts`](scripts.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) and [`Update`](../ae-app/update.md) in which scripts run. |
| [`Target`](target.md) | Another object of the scene, which is chosen in the editor. |

## Enums

| Name | What it is |
|---|---|
| [`Meeting`](meeting.md) | Something that scripts on an object are told. |

## Traits

| Name | What it is |
|---|---|
| [`AddScript`](addscript.md) | Adds scripts to an application. |
| [`Field`](field.md) | A type that a field in the editor can have: `f32`, `i32`, `u32`, `bool`, `String`, `Vec3`, [`Hue`](hue.md) and [`Target`](target.md). |
| [`Fields`](fields.md) | What [`script!`](index.md#script) knows about a script. |
| [`Script`](script.md) | What an object does. |

## Macros

### script

Declares a script and what can be set in the editor.

Fields with a value are shown there, with their comment as the help. The value is the
default. `#[range(..)]` and `#[unit("..")]` may stand between the comment and the name, in
this order. Fields without a value belong to the script alone and begin empty. See
[`Field`](field.md) for the types that can be shown.

The name of the type is what scenes remember, so renaming it takes it off its objects.

## Functions

### end

```rust
fn end(world: &mut World)
```

Ends all scripts, as if their objects were gone. For programs that throw a world away.

**Parameters**

- `world`: `&mut World`
