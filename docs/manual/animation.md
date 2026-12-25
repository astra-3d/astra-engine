---
title: "Animation"
description: "Characters that stand, walk, run and strike."
---

# Animation

A model with bones moves if its object has the part `Animation` beside its shape. The project needs the gem:

```rust
use ae_gem_animation_client::AnimationClientGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(AnimationClientGem);
```

The model is a `.glb` or `.gltf` file with a skeleton and its movements in one file, as Blender exports it. `models/mannequin.glb` of the example project is one: a mannequin with 46 movements by Quaternius, free for everything (CC0). Its movements do for a first version of most games.

## Walking by itself

By default a character looks at how fast it goes, and stands, walks or runs. The movement is as fast as the feet have to be, so they do not slide. It does not matter who moves the object: a script, physics, or something that it is inside of.

The part has the names of the three movements. `Idle`, `Walk` and `Run` are found by themselves, also as `Armature|Walk` or `Walk_Loop`. The mannequin runs with `Jog_Fwd`. Models look along -Z, the blue arrow backwards.

## From scripts

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Strikes with the left button of the mouse, and dances with T.
    pub struct Fighter {
        has_hit: bool,
    }
}

impl Script for Fighter {
    fn update(&mut self, me: &mut Me) {
        let strikes = me.is_animating("Punch_Cross");
        if me.button_pressed(MouseButton::Left) && !strikes {
            // Once, and then it does again what it did before.
            me.animate(Act::once("Punch_Cross").speed(1.2).fade(0.08));
            self.has_hit = false;
        }
        // The fist is in front in the middle of the movement.
        if strikes && !self.has_hit && me.animation_part() > 0.33 {
            self.has_hit = true;
            log::info!("hit");
        }
        if me.key_pressed(KeyCode::KeyT) {
            // Again and again, until something else begins.
            me.animate("Dance");
        }
        if me.key_pressed(KeyCode::KeyG) {
            me.walk_again();
        }
    }
}
```

[`Animated`](../api/ae-gem-animation-client/part.md) has all of it. A movement can be interrupted at any time and goes over softly to the next one.

## Movements of others

A character can do movements that were made for somebody else. Choose their files under `More movements` in the part `Animation`, and all of their movements come after the own ones. In the example project a short knight with a large head dances and fences like the mannequin.

Two people need nothing in common: neither the size, nor the names of the joints, nor how many there are in the back. The joints are found by their usual names, as Blender, Mixamo, Unreal, Unity and VRM write them. Arms and legs point to where those of the other one point, steps are as long as the legs allow, and feet do not slide. Hands that hold the same thing come together. Animals and machines can only take movements from a skeleton with the same names of joints.

If both have a movement with the same name, `Walk` is the own one, and `mannequin:Walk` that of `mannequin.glb`. A graph for several bodies should name parts of the body, such as `upper body` or `right arm`, and not joints of one skeleton.

## Making a movement

A double click on a file that ends in `.aclip` opens the panel "Movement", and "Open a movement" at its top makes a new one. Keys say what is where at which time, and everything between them follows. `movements/wave.aclip` of the example project is one: the mannequin waves while it goes on breathing.

1. **Model and what is below.** At the right, choose the model, and under "Changes" a movement that the keys change. Without one they change how the model stands.
2. **Take hold of something.** Click a joint in the picture or in the list. W moves and E turns; with Cmd or Ctrl it turns in steps of 15 degrees. Every change puts a key at the time that is shown.
3. **Hands and feet.** The orange rings hold them at a place, and arms and legs bend for that. The button with the footprints holds both feet where they are. Then pull the hips down, and the character crouches.
4. **Faces.** A model with shapes has a slider for each. A name without a side moves both; search for it to find each side.
5. **Time.** Click above the lines to go to a time, and press Space to play. Drag keys, or a rectangle around several. A double click on a line puts a key there, Backspace removes the chosen ones, and Cmd C and Cmd V copy them to the time that is shown. The wheel above the lines zooms.
6. **From key to key.** "Goes on" says whether a chosen key leads smoothly, evenly or at once to the next.

Everything is saved by itself. To use a movement, add its file under `More movements` in the part `Animation`. It has the name of its file: `me.animate(Act::once("wave"))`, or a state in a graph. Other people can do it as well, however tall they are.

## Faces

A model with shapes that blend, also called morph targets, blend shapes or shape keys, has the part `Animation` for them too. Movements of the file and of the panel "Movement" move them, and scripts can:

```rust
use ae_gem_animation_client::Animated;
use astra_engine_client::prelude::*;

script! {
    /// Is glad about visitors.
    pub struct Host {}
}

impl Script for Host {
    fn on_trigger_enter(&mut self, me: &mut Me, _: Entity) {
        // So much of it, in how many seconds. Both sides, as the name has none.
        me.set_shape("mouthSmile", 0.8, 0.3);
        me.set_shape("browInnerUp", 0.4, 0.2);
    }

    fn on_trigger_exit(&mut self, me: &mut Me, _: Entity) {
        // Its movements have the whole face again.
        me.free_shape("", 0.6);
    }
}
```

Names are those of the file; many use the 52 of ARKit, such as `jawOpen` and `eyeBlinkLeft`. Eyes blink by themselves if there are shapes for it. The part has a switch for that, and scripts have `me.set_blinking`. In a graph, a layer for the joint `face` moves only the face. `scenes/faces.ascene` of the example project has a head with five feelings.

## Two things at once

An arm can strike while the legs walk on. `only` takes the name of a joint of the skeleton, and the movement is seen in it and in all that hangs on it. The mannequin has `DEF-spine.001` for the upper body and `DEF-upper_arm.R` for the right arm.

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

fn strike(me: &mut Me) {
    me.animate(Act::once("Sword_Attack").only("DEF-spine.001"));
}
```

This needs no graph. Several parts of the body can do something of their own, and a new movement for the same part goes over softly from the old one.

## Parts of a movement, one after the other

A movement of the file can be cut into pieces. `starts_at` and `ends_at` say from where to where, from 0 to 1, and `then` says what comes next:

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Lifts the sword while the button is held, and strikes when it is let go.
    pub struct Swordsman {}
}

impl Script for Swordsman {
    fn update(&mut self, me: &mut Me) {
        if me.button_pressed(MouseButton::Left) {
            let lifts = Act::once("Sword_Attack").ends_at(0.25);
            // It repeats this small piece until it is told to go on.
            let holds = Act::new("Sword_Attack").starts_at(0.25).ends_at(0.3);
            let strikes = Act::once("Sword_Attack").starts_at(0.3).speed(1.3);
            me.animate(lifts.only("upper body").then(holds).then(strikes));
        }
        if me.button_released(MouseButton::Left) {
            me.next_animation();
        }
    }
}
```

## Movements that go somewhere

Some rolls and blows go away from their object in the file. With `travels` the shape stays with its object, and the script lets the object go as far as the movement does. So walls still stop it.

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Rolls with E.
    pub struct Roller {}
}

impl Script for Roller {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyE) {
            me.animate(Act::once("Roll_RM").travels());
        }
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let way = me.animation_travel();
        me.walk(way);
    }
}
```

If the body also turns round in the movement, `me.animation_turn()` says by how much in this tick, in radians. Turn the object by it.

A character of the physics gem takes a speed: `me.go(me.animation_travel() / me.delta())`.

**Arriving.** A movement that climbs a wall was made for one height, and one that strikes for one distance. `arrives` says where the body has to be, and when. The steps become longer or shorter, so that it is there in time:

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

/// Jumps at somebody, so that the blow lands in front of them.
fn attack(me: &mut Me, enemy: Entity) {
    let Some(there) = me.position_of(enemy) else {
        return;
    };
    let way = (there - me.position()).with_y(0.0);
    // One metre in front of them.
    let before = me.place() + (way - way.normalize_or_zero());
    // The sword comes down when 0.4 of the movement is done.
    me.animate(Act::once("Sword_Attack_RM").arrives(before, 0.4).facing(way));
}
```

The script goes by `animation_travel` and `animation_turn` as above. Without a way of its own in the file, a movement can do it as well.

## Hair, tails and capes

Give a model the part "Hair, tail, cape" beside its `Animation`, and what hangs on it swings by itself: it stays behind when the body turns, flies when it runs, hangs down, and does not go through the body. `scenes/foxes.ascene` of the example project has foxes with tails and ears, and a knight with a cape.

- **Joints** can stay empty if the names in the file say what they are, such as `Tail1`, `hair_front` or `Cape.L`. Otherwise write the first joint of each, with commas between them. What swings needs joints of its own; a cape with one joint is a stiff board that swings, and one with a few chains of joints flows.
- **Firm** says how much it holds its form, **Calm** how soon it comes to rest, **Heavy** how much it hangs down, **Air** how much wind takes it along, and **Bends** how far it may go at most.
- **Others** has the same settings for other joints, so a cape can be heavier than hair.

As long as a character stands as in its file, everything hangs as it was drawn, so nothing has to be made for this. Movements that move a tail are still seen, and the swinging comes on top. The wind is one for everybody: `me.world().insert_resource(Breeze { way: Vec3::X * 6.0, gusts: 0.5 })`.

## The world

A character with a graph puts its feet on steps and slopes by itself, if the project has the physics gem and the ground a collider. The part has a switch for it. Scripts can do more:

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Looks at a visitor and opens a door for them. A blow throws it over.
    pub struct Porter {
        visitor: Target = Target::NONE,
        handle: Target = Target::NONE,
        lies: f32,
    }
}

impl Script for Porter {
    fn start(&mut self, me: &mut Me) {
        if let Some(visitor) = me.target(self.visitor) {
            // It follows them, until `me.look_ahead()`.
            me.look_with_head(visitor);
        }
    }

    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyO)
            && let Some(handle) = me.target(self.handle)
        {
            me.reach("right hand", handle);
        }
        if me.key_pressed(KeyCode::KeyC) {
            me.take_back("right hand");
        }
        if me.key_pressed(KeyCode::KeyH) {
            // 3 m/s backwards.
            me.fall(Vec3::new(0.0, 0.0, 3.0));
        }
        self.lies = if me.lies_still() { self.lies + me.delta() } else { 0.0 };
        if self.lies > 2.0 {
            me.get_up(1.2);
        }
    }
}
```

Joints have their name in the file, and for people also a plain one that is the same for every model: `hips`, `upper body`, `chest`, `neck`, `head`, and with `left` or `right` in front `shoulder`, `arm`, `forearm`, `hand`, `leg`, `shin`, `foot` and `toes`. `only` takes them too. Skeletons of Blender, Mixamo, Unreal and VRM are known.

**Hit.** `me.flinch("head", kick)` lets a part of the body give way to a blow and come back, while it goes on with whatever it does. The kick is a speed in m/s: 3 is a push, 10 is a hard blow. `me.flinch_at(place, kick)` finds the part by itself, such as where a ray has hit. It needs no movement in the file, works for animals too, and thousands can do it at once. For somebody who is thrown over there is `me.fall`.

**Hands and feet at things.** `reach` can take a foot too, such as on a pedal. `me.reach_turned("left hand", rifle, turn)` also turns the hand with the thing.

**In the hand.** Put the sword inside of the character in the scene, move it to the hand while the character stands as in its file, and give it the part `Held`. Scripts take things with `me.hold(sword, "right hand")` and let them go with `me.put_down(sword)`.

**Falling.** The object stays with the body, also a character around the model, which cannot walk until `get_up`. While it lies, `me.is_down()` is true. If the file has a movement that gets up, begin it together with `get_up`.

In `scenes/crowd.ascene` of the example project the hero has stairs, a slope, a sword (F), something to point at (L), and falls and gets up with K.

## Graphs

A graph says what a character does when, so that a script need not. Choose "What a graph says" in the part and a file that ends in `.agraph`. A double click opens it in the panel "Animation". `graphs/hero.agraph` of the example project is one. It is JSON, so it can also be written by hand; "Open as text" in the menu of the file does that:

```json
{
  "values": [{ "name": "armed" }],
  "layers": [
    {
      "states": [
        { "name": "Go", "fits": true, "does": { "line": {
          "by": "speed",
          "motions": [[0, "Idle"], [1.05, "Walk"], [5.8, "Jog_Fwd"]]
        } } },
        { "name": "Hurt", "once": true, "does": { "motion": "Hit_Chest" } }
      ],
      "ways": [
        { "to": "Hurt", "when": [{ "fired": "hit" }], "fade": 0.05 },
        { "from": ["Hurt"], "to": "Go", "after": 0.8 }
      ]
    },
    {
      "joint": "DEF-spine.001",
      "states": [
        { "name": "Free", "does": "nothing" },
        { "name": "Guard", "does": { "motion": "Sword_Idle" } }
      ],
      "ways": [
        { "from": ["Free"], "to": "Guard", "when": [{ "on": "armed" }] },
        { "from": ["Guard"], "to": "Free", "when": [{ "off": "armed" }] }
      ]
    }
  ],
  "events": [{ "motion": "Walk", "at": 0.5, "name": "step" }]
}
```

- **Values** are numbers that scripts set: `me.switch_animation("armed", true)`, `me.set_animation_value("fear", 0.5)`, and `me.fire_animation("hit")` for something that happens once. `speed`, `ahead`, `aside`, `climb` and `turn` are always there: how fast it goes over the ground, to the front, to its right and up in metres per second, and how fast it turns in degrees per second.
- **States** do nothing, one `motion`, a `line` that mixes two movements by a value, a `plane` that mixes by two, such as walking to all sides, or a `choose` that [finds its movements by itself](#movements-that-choose-themselves). `fits` lets the feet go as fast as the ground. `once` stops at the end.
- **Ways** lead from one state to another when everything in `when` is so, see [Conditions](#conditions). `after` waits until so much of the movement is done. Without `from` a way begins in every state. The first way that can be gone is taken.
- **Layers** go over those before, for a `joint` and what hangs on it. `much` says how much one counts, as a number or the name of a value. With `added_to` a layer adds how its movement differs from another one, which is good for aiming or for breathing over everything else.
- **Events** tell scripts when a movement comes to a place, such as a foot that comes down. A script hears them with `me.listen`, as [`Happened`](../api/ae-gem-animation-client/happened.md), also if the model is inside of its object.

- **Mirrored** states show their movement with left and right changed, so one blow is enough for both hands.
- **Changes in the middle.** When a way is gone while an arm is still striking, the arm swings on a little and is then led to where the next movement wants it. This needs no setting.

`me.animate` goes over what the graph says, and `me.walk_again` ends that. A mistake in a graph is told in the console with the name that is not there. [`Graph`](../api/ae-gem-animation/graph.md) has all of it.

### Conditions

| In the file | It is so when |
|---|---|
| `{ "above": ["speed", 3] }`, `{ "below": ["speed", 3] }` | A value is larger or smaller |
| `{ "on": "armed" }`, `{ "off": "armed" }` | A script has switched it on or off |
| `{ "fired": "hit" }` | A script has fired it. The way that is gone uses it up |
| `{ "for": 0.5 }` | It has been in the state for so many seconds |
| `{ "during": "next" }` | A [moment that goes on](#moments-that-go-on-and-curves) is going on |
| `{ "in": "Land" }` | It is in this state inside of the one where the way begins |
| `{ "any": [..] }`, `{ "all": [..] }`, `{ "not": .. }` | One of them, all of them, or the opposite |

### States inside of states

A large graph is easier to read when states that belong together are inside of one. `graphs/fighter.agraph` of the example project has "Air", with jumping, flying and landing inside, and "Combo" with three blows.

```json
{ "name": "Air", "does": { "inside": {
  "states": [
    { "name": "Jump", "once": true, "does": { "motion": "Jump_Start" } },
    { "name": "Fly", "does": { "motion": "Jump" } }
  ],
  "ways": [{ "from": ["Jump"], "to": "Fly", "after": 0.8 }]
} } }
```

- A way to "Air" begins in the first state inside. A way from "Air" can be gone from every state inside, and is asked before the ways in there. So "hurt" needs one way, however many blows there are.
- Scripts see the whole name: `me.is_in_state("Air")` is true in all of them, and `"Air/Fly"` only in that one.
- A **junction** is a place where ways meet and part again. Nobody stays there: a way to a junction is only gone if one from there can be gone too. With five states that all lead to three others, it saves twelve arrows.

### Moments that go on, and curves

An event with an end goes on for a while:

```json
"events": [
  { "motion": "Punch_Cross", "at": 0.22, "until": 0.42, "name": "hurts" },
  { "motion": "Punch_Cross", "at": 0.4, "until": 0.9, "name": "next" }
]
```

While it does, `me.is_during("hurts")` is true, so a script knows when the fist can hit something. Scripts that listen hear its beginning, and its end with `is_over`. A blow that is interrupted ends its moments as well, so nothing stays open. In a graph, "strike again" can be allowed only `during` "next": that is how blows follow each other.

A **curve** sets a value while a movement is seen, for example how much a hand holds on, or how strongly dust flies:

```json
"curves": [{ "motion": "Punch_Cross", "value": "weight",
  "keys": [{ "at": 0, "to": 0 }, { "at": 0.3, "to": 1 }, { "at": 0.8, "to": 0 }] }]
```

Scripts read it with `me.animation_value("weight")`, and mixes, layers and conditions can use it. Without a movement that sets it, it is what scripts have set.

### How much a layer counts for each joint

A layer for the upper body that begins at the hips with all its force looks broken in the waist. `"shares": [["upper body", 0.4], ["chest", 1]]` lets it count a little in the belly and wholly from the chest on. Each share is for a joint and what hangs on it, until the next one.

### Movements that choose themselves

Starting, stopping, turning round and going backwards would need many states. With "Choose by itself" one state is enough. It gets a list of movements, and some times in a second it goes on in them where the pose is most like that of now and the way is most like the one that the character wants to go:

```json
{ "name": "Go", "does": { "choose": { "motions": ["walks:Stand", "walks:Walk", "walks:Turns", "Jog_Fwd"] } } }
```

- Best are long recordings of a person who walks through a room, with starts, stops and turns. They can come from [another file](#movements-of-others). Loops on the spot can be among them.
- What is not in the movements cannot be shown. If nobody walks backwards in them, the character will do something else.
- Say in `update` where it wants to go, before you even that out: `me.want_to_go(wish)`. It then starts and turns in time. Without that, it goes by the walk of its character.
- Feet that stand are held on the ground.
- It is for the first layer, and for bodies with two legs. Other layers, states and `me.animate` work as always.

`graphs/roam.agraph` of the example project does this for the hero in `scenes/crowd.ascene`, with recordings in `models/walks.glb`.

### The panel

It shows the graph in the middle, with the timeline below. At the left are all layers and states, and the movements of the model. At the right is a character that does what the graph says, with what is selected below it. Everything is saved by itself, and the lines between the parts can be moved.

- **States.** A right click or a double click on the ground adds one. Drag from the dot at the edge of a card to another card for a way; let go over the ground, and a new state is made there. Drag a card to move it. The green one is the first.
- **Ways.** Click an arrow to set what has to be so. Two heads mean that there are several ways. "Every state" is where ways begin that can always be gone.
- **States inside.** "Put inside of a new state" in the menu of a card does that with all that are selected. A double click goes inside, and Escape or a click on the names above the cards goes back.
- **All states** are at the left below each other. What runs is green there too, with its time, in every layer. A click selects a state wherever it is.
- **Layers.** The second name in the bar at the top. With nothing selected, the settings of the layer and the values are shown.
- **Trying it.** Below the character are how fast it goes and turns, and your values. The state that runs is green and fills up as its movement goes on, and an arrow shines when its way is gone.
- **The timeline.** Click a movement at the left to see it alone, and drag along the line to look at a place in it. The plus adds a moment there, one that goes on, or a key of a curve. Drag them, also the end of one that goes on; name or set them above, or remove them with Backspace. A double click on a curve adds a key. A double click on a movement makes a state of it.
- **In the game.** While the game runs, the panel shows the character that is selected, or the first one with this graph. Changes arrive there at once.

## Many characters

The graphics card works out the bones, and only of those who can be seen. Copies of one model share everything. Those with a graph, or who do two things at once, are mixed on the processor. That is fast too, but keep graphs for heroes and important enemies: the thousands need none. Somebody in a crowd who does something with one arm goes back to the crowd by itself afterwards. `scenes/crowd.ascene` of the example project has 2,000 people who stroll around, and a hero to walk among them.

## Limits

Only people can fall and get up, not animals. Feet of animals are not put on uneven ground either. A cape swings by its joints; there is no cloth without joints, such as a flag made of a mesh alone. What swings does not notice walls and other characters, only the body itself and the ground. Feet need colliders that do not move freely; they do not stand on a crate that falls. [The plan](../animation.md) says what comes next. In the editor a character stands as in its file until the game runs.
