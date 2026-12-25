---
title: "ae-gem-ai"
description: "A gem for characters that notice, remember, decide and work together, on servers too."
source: "gems/ai/shared"
generated: true
---

# ae-gem-ai

Characters that notice, remember, decide and work together.

Give somebody [`Senses`](senses.md) and a [`Side`](side.md), and [`Memory`](memory.md) fills with what they see and hear of
others. Scripts ask with [`Aware`](aware.md), or [`AwareOne`](awareone.md) in a crowd. With a `plan` they decide what
to do, or they follow a file with states, see `mind`. A [`Squad`](squad.md) works together, and [`Tactics`](tactics.md) finds cover and good places to stand. A
[`Director`](director.md) decides how many enemies there are, by how the players are doing.

## Network

Nothing replicates or persists. The server decides, and clients see what characters do.

## Structs

| Name | What it is |
|---|---|
| [`Abilities`](abilities.md) | All kinds of tasks and facts that an application has. |
| [`AiGem`](aigem.md) | Lets characters notice each other and decide what to do. |
| [`Asked`](asked.md) | Said to the scripts of an object whose behaviour asks them to do something, in every tick until one of them [answers](asked.md#answer) that it is over. |
| [`Behaviour`](behaviour.md) | What somebody or something does when, as in its file, which is JSON and ends in `.abehaviour`. |
| [`Brain`](brain.md) | Lets an object do what a [`Behaviour`](behaviour.md) says. |
| [`Choice`](choice.md) | One of the plans of [`best`](index.md#best). |
| [`Choice`](choice.md) | One of the plans of [`best`](index.md#best). |
| [`Danger`](danger.md) | Makes everything around an entity dangerous. |
| [`Director`](director.md) | Leads a game by how hard-pressed the players are, the ones with [`Stress`](stress.md). |
| [`Entered`](entered.md) | Said to the scripts of an object whose [`Brain`](brain.md) has come into another state. |
| [`Fact`](fact.md) | Something that every behaviour can ask by its name, such as how far away the enemy is. |
| [`Forgotten`](forgotten.md) | Said to the scripts of somebody who has forgotten an enemy that it was sure of. |
| [`Job`](job.md) | A task that goes on: what it is set to, and what it remembers. |
| [`Kept`](kept.md) | What a [`Brain`](brain.md) knows, to go on with it at another time. |
| [`Known`](known.md) | What somebody knows about another one. |
| [`Memory`](memory.md) | What somebody with [`Senses`](senses.md) knows about others. |
| [`Mind`](mind.md) | Where a script is in its plan. |
| [`Mind`](mind.md) | Where a script is in its plan. |
| [`Noise`](noise.md) | Something that can be heard. |
| [`Noises`](noises.md) | The noises of this tick. |
| [`Noticed`](noticed.md) | Said to the scripts of somebody who is now sure of an enemy. |
| [`Own`](own.md) | Something that a behaviour remembers under a name. |
| [`Places`](places.md) | What a good place is like. |
| [`Plan`](plan.md) | A piece of a plan, with all that belongs to it. |
| [`Plan`](plan.md) | A piece of a plan, with all that belongs to it. |
| [`Ready`](ready.md) | A behaviour that can be followed. |
| [`Relations`](relations.md) | Relations of sides that hold as long as this object is in the world. |
| [`Score`](score.md) | A part of how much a state matters: 0 where the value is `from`, and 1 where it is `to`. |
| [`Sense`](sense.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which everybody looks around. |
| [`Senses`](senses.md) | What somebody can see and hear. |
| [`Setting`](setting.md) | Something that a kind of task can be set to. |
| [`Shared`](shared.md) | What squads and the whole world know together. |
| [`Side`](side.md) | On whose side somebody is. |
| [`Sides`](sides.md) | What all sides are to each other. |
| [`Spot`](spot.md) | A place at something that somebody has for itself. |
| [`Squad`](squad.md) | A group that works together: whoever has the same name in it. |
| [`State`](state.md) | Something that it does until a way leads to another state. |
| [`Step`](step.md) | A way that somebody has gone. |
| [`Stress`](stress.md) | How hard-pressed somebody is, from 0 to 1. |
| [`Task`](task.md) | Something to do, by the name of a [`TaskKind`](taskkind.md), and what that is set to. |
| [`TaskKind`](taskkind.md) | A kind of task, which every behaviour can use by its name. |
| [`Think`](think.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which behaviours go on. |
| [`Threat`](threat.md) | A [`Danger`](danger.md) at its place. |
| [`Usable`](usable.md) | Something that others can use, each at a place of their own. |
| [`Used`](used.md) | Said to the scripts of a thing when somebody begins to use it, and when they end. |
| [`Way`](way.md) | A way from one state to another. |

## Enums

| Name | What it is |
|---|---|
| [`Begins`](begins.md) | How the first of several states is chosen. |
| [`Does`](does.md) | How a piece of a plan goes. |
| [`Formation`](formation.md) | How a group walks behind its leader. |
| [`Holds`](holds.md) | What a value can be. |
| [`How`](how.md) | How somebody was noticed last. |
| [`MindError`](minderror.md) | Why a behaviour could not be used. |
| [`Much`](much.md) | A number, or the name of a value. |
| [`Phase`](phase.md) | What a [`Director`](director.md) does at a moment. |
| [`Relation`](relation.md) | What two sides are to each other. |
| [`Set`](set.md) | What something of a task is set to. |
| [`Takes`](takes.md) | What a [`Setting`](setting.md) takes, with what it is if nothing is set. |
| [`Test`](test.md) | Something that has to be so. |
| [`Thing`](thing.md) | What a value of a behaviour is at a moment. |
| [`Whose`](whose.md) | Who shares a value. |

## Traits

| Name | What it is |
|---|---|
| [`AddMind`](addmind.md) | Adds tasks and facts to an application. |
| [`Asks`](asks.md) | Asking for good places, for [`Me`](../ae-script/me.md) and for [`One`](../ae-script/one.md) of a crowd. |
| [`Aware`](aware.md) | Noticing others, for [`Me`](../ae-script/me.md). |
| [`AwareOne`](awareone.md) | The same for [`One`](../ae-script/one.md) of a crowd. |
| [`Directs`](directs.md) | Leading a game, for [`Me`](../ae-script/me.md). |
| [`Minds`](minds.md) | Asking and changing the [`Brain`](brain.md) of an object, for [`Me`](../ae-script/me.md). |
| [`MindsOne`](mindsone.md) | The part of [`Minds`](minds.md) that there is for [`One`](../ae-script/one.md) of a crowd. |
| [`Tactics`](tactics.md) | Working together and choosing good places, for [`Me`](../ae-script/me.md). |
| [`TacticsOne`](tacticsone.md) | The same as [`Tactics`](tactics.md), for [`One`](../ae-script/one.md) of a crowd. |
| [`Thinks`](thinks.md) | A script that decides with a plan. |
| [`ThinksOne`](thinksone.md) | A script that decides with a plan. |
| [`UsesThings`](usesthings.md) | Using things in the world, for [`Me`](../ae-script/me.md). |

## Functions

### act

```rust
fn act<S>(
    name: &'static str,
    act: impl Fn(&mut S, &mut Me<'_>) + Send + Sync + 'static,
) -> Plan<S>
```

Does something at once, which always works.

**Parameters**

- `name`: `&'static str`
- `act`: [`impl Fn(&mut S, &mut Me<'_>) + Send + Sync + 'static`](../ae-script/me.md)

**Returns** [`Plan<S>`](plan.md)

### act

```rust
fn act<S>(
    name: &'static str,
    act: impl Fn(&mut S, &mut One<'_>) + Send + Sync + 'static,
) -> Plan<S>
```

Does something at once, which always works.

**Parameters**

- `name`: `&'static str`
- `act`: [`impl Fn(&mut S, &mut One<'_>) + Send + Sync + 'static`](../ae-script/one.md)

**Returns** [`Plan<S>`](plan.md)

### again

```rust
fn again<S>(what: Plan<S>) -> Plan<S>
```

Again and again, until it fails.

**Parameters**

- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### again

```rust
fn again<S>(what: Plan<S>) -> Plan<S>
```

Again and again, until it fails.

**Parameters**

- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### all

```rust
fn all<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

One after the other. It fails with the first that fails, and also if a [`when`](index.md#when)
that it has already passed is no longer so.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### all

```rust
fn all<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

One after the other. It fails with the first that fails, and also if a [`when`](index.md#when)
that it has already passed is no longer so.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### always

```rust
fn always<S>(what: Plan<S>) -> Plan<S>
```

Is done also if it fails, for what does not matter.

**Parameters**

- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### always

```rust
fn always<S>(what: Plan<S>) -> Plan<S>
```

Is done also if it fails, for what does not matter.

**Parameters**

- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### at_most

```rust
fn at_most<S>(seconds: f32, what: Plan<S>) -> Plan<S>
```

Fails if it takes longer than some seconds.

**Parameters**

- `seconds`: `f32`
- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### at_most

```rust
fn at_most<S>(seconds: f32, what: Plan<S>) -> Plan<S>
```

Fails if it takes longer than some seconds.

**Parameters**

- `seconds`: `f32`
- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### best

```rust
fn best<S>(options: impl IntoIterator<Item = Choice<S>>) -> Plan<S>
```

The one with the highest score at this moment, made of [`option`](index.md#option)s. It changes to
another one only if that is clearly better, and tries the next best if one fails.

**Parameters**

- `options`: [`impl IntoIterator<Item = Choice<S>>`](choice.md)

**Returns** [`Plan<S>`](plan.md)

### best

```rust
fn best<S>(options: impl IntoIterator<Item = Choice<S>>) -> Plan<S>
```

The one with the highest score at this moment, made of [`option`](index.md#option)s. It changes to
another one only if that is clearly better, and tries the next best if one fails.

**Parameters**

- `options`: [`impl IntoIterator<Item = Choice<S>>`](choice.md)

**Returns** [`Plan<S>`](plan.md)

### change_behaviour

```rust
fn change_behaviour(
    world: &mut World,
    file: &str,
    behaviour: &Behaviour,
) -> Result<(), MindError>
```

Gives another behaviour to all who follow this file of the project, as if it had been changed.
They go on in the states in which they are. That is how an editor shows a change at once.

#### Errors

If it cannot be followed. Then all go on as before.

**Parameters**

- `world`: `&mut World`
- `file`: `&str`
- `behaviour`: [`&Behaviour`](behaviour.md)

**Returns** [`Result<(), MindError>`](minderror.md)

### first

```rust
fn first<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

The first of these that does not fail. It looks at them from the beginning in each
tick, so what matters more comes first and interrupts what comes later.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### first

```rust
fn first<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

The first of these that does not fail. It looks at them from the beginning in each
tick, so what matters more comes first and interrupts what comes later.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### load

```rust
fn load(folder: &Path, file: &str, can: &Abilities) -> Result<Ready, MindError>
```

Reads a behaviour with all files inside of it, and finds everything that it names.

#### Errors

If a file cannot be read, or names something that is not there.

**Parameters**

- `folder`: `&Path`
- `file`: `&str`
- `can`: [`&Abilities`](abilities.md)

**Returns** [`Result<Ready, MindError>`](ready.md)

### opposite

```rust
fn opposite<S>(what: Plan<S>) -> Plan<S>
```

Fails when it is done, and is done when it fails.

**Parameters**

- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### opposite

```rust
fn opposite<S>(what: Plan<S>) -> Plan<S>
```

Fails when it is done, and is done when it fails.

**Parameters**

- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### option

```rust
fn option<S>(
    name: &'static str,
    score: impl Fn(&mut S, &mut Me<'_>) -> f32 + Send + Sync + 'static,
    plan: Plan<S>,
) -> Choice<S>
```

A plan with a score that says how much it matters now, usually from 0 to 1. With 0
or less it is not chosen. Multiply several [`rise`](index.md#rise)s if all of them have to be so.

**Parameters**

- `name`: `&'static str`
- `score`: [`impl Fn(&mut S, &mut Me<'_>) -> f32 + Send + Sync + 'static`](../ae-script/me.md)
- `plan`: [`Plan<S>`](plan.md)

**Returns** [`Choice<S>`](choice.md)

### option

```rust
fn option<S>(
    name: &'static str,
    score: impl Fn(&mut S, &mut One<'_>) -> f32 + Send + Sync + 'static,
    plan: Plan<S>,
) -> Choice<S>
```

A plan with a score that says how much it matters now, usually from 0 to 1. With 0
or less it is not chosen. Multiply several [`rise`](index.md#rise)s if all of them have to be so.

**Parameters**

- `name`: `&'static str`
- `score`: [`impl Fn(&mut S, &mut One<'_>) -> f32 + Send + Sync + 'static`](../ae-script/one.md)
- `plan`: [`Plan<S>`](plan.md)

**Returns** [`Choice<S>`](choice.md)

### random

```rust
fn random<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

Any of these, another one each time.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### random

```rust
fn random<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

Any of these, another one each time.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### rests

```rust
fn rests<S>(seconds: f32, what: Plan<S>) -> Plan<S>
```

After it has ended, it fails for some seconds, such as a strong blow that needs a
rest.

**Parameters**

- `seconds`: `f32`
- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### rests

```rust
fn rests<S>(seconds: f32, what: Plan<S>) -> Plan<S>
```

After it has ended, it fails for some seconds, such as a strong blow that needs a
rest.

**Parameters**

- `seconds`: `f32`
- `what`: [`Plan<S>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### rise

```rust
fn rise(value: f32, low: f32, high: f32) -> f32
```

From 0 at `low` to 1 at `high`, for scores that get more, such as with anger. If `low` is
the greater one, it gets less, such as with distance.

```rust
use ae_gem_ai::rise;

assert_eq!(rise(7.0, 5.0, 9.0), 0.5);
// The nearer, the better.
assert_eq!(rise(2.0, 10.0, 2.0), 1.0);
```

**Parameters**

- `value`: `f32`
- `low`: `f32`
- `high`: `f32`

**Returns** `f32`

### run

```rust
fn run<S>(
    name: &'static str,
    act: impl Fn(&mut S, &mut Me<'_>) -> Does + Send + Sync + 'static,
) -> Plan<S>
```

Does something until it is done, or cannot be done. The name is what the editor
shows.

**Parameters**

- `name`: `&'static str`
- `act`: [`impl Fn(&mut S, &mut Me<'_>) -> Does + Send + Sync + 'static`](../ae-script/me.md)

**Returns** [`Plan<S>`](plan.md)

### run

```rust
fn run<S>(
    name: &'static str,
    act: impl Fn(&mut S, &mut One<'_>) -> Does + Send + Sync + 'static,
) -> Plan<S>
```

Does something until it is done, or cannot be done. The name is what the editor
shows.

**Parameters**

- `name`: `&'static str`
- `act`: [`impl Fn(&mut S, &mut One<'_>) -> Does + Send + Sync + 'static`](../ae-script/one.md)

**Returns** [`Plan<S>`](plan.md)

### together

```rust
fn together<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

All at the same time, such as walking and shooting. It is done with the last of
them, and fails with the first that fails.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### together

```rust
fn together<S>(plans: impl IntoIterator<Item = Plan<S>>) -> Plan<S>
```

All at the same time, such as walking and shooting. It is done with the last of
them, and fails with the first that fails.

**Parameters**

- `plans`: [`impl IntoIterator<Item = Plan<S>>`](plan.md)

**Returns** [`Plan<S>`](plan.md)

### wait

```rust
fn wait<S>(seconds: f32) -> Plan<S>
```

Does nothing for some seconds.

**Parameters**

- `seconds`: `f32`

**Returns** [`Plan<S>`](plan.md)

### wait

```rust
fn wait<S>(seconds: f32) -> Plan<S>
```

Does nothing for some seconds.

**Parameters**

- `seconds`: `f32`

**Returns** [`Plan<S>`](plan.md)

### when

```rust
fn when<S>(
    test: impl Fn(&mut S, &mut Me<'_>) -> bool + Send + Sync + 'static,
) -> Plan<S>
```

Is done if something is so, and fails if not. Inside of [`all`](index.md#all), it has to stay so
while the pieces after it go on.

**Parameters**

- `test`: [`impl Fn(&mut S, &mut Me<'_>) -> bool + Send + Sync + 'static`](../ae-script/me.md)

**Returns** [`Plan<S>`](plan.md)

### when

```rust
fn when<S>(
    test: impl Fn(&mut S, &mut One<'_>) -> bool + Send + Sync + 'static,
) -> Plan<S>
```

Is done if something is so, and fails if not. Inside of [`all`](index.md#all), it has to stay so
while the pieces after it go on.

**Parameters**

- `test`: [`impl Fn(&mut S, &mut One<'_>) -> bool + Send + Sync + 'static`](../ae-script/one.md)

**Returns** [`Plan<S>`](plan.md)

## Constants

### BEHAVIOUR

```rust
const BEHAVIOUR: &str = "behaviour";
```

The key of the part that lets an object follow a behaviour.

### DANGER

```rust
const DANGER: &str = "danger";
```

The key of the part that others run away from.

### DEEPEST

```rust
const DEEPEST: usize = 6;
```

How deep states can be inside of each other.

### DIRECTOR

```rust
const DIRECTOR: &str = "director";
```

The key of the part that decides how hard the game is.

### INNER

```rust
const INNER: &[(&str, bool, &str)] = _;
```

What a behaviour knows about itself. These names are asked like those of
[`Fact`](fact.md)s: each with whether it is a target, and what it is.

### MOST_SETTINGS

```rust
const MOST_SETTINGS: usize = 10;
```

The most settings that a kind of task has.

### RELATIONS

```rust
const RELATIONS: &str = "relations";
```

The key of the part that says what sides are to each other.

### SENSES

```rust
const SENSES: &str = "senses";
```

The key of the part that lets an object see and hear.

### SIDE

```rust
const SIDE: &str = "side";
```

The key of the part that says on whose side an object is.

### SQUAD

```rust
const SQUAD: &str = "squad";
```

The key of the part that says with whom an object works together.

### STRESS

```rust
const STRESS: &str = "stress";
```

The key of the part that tells a director how a player is doing.

### USABLE

```rust
const USABLE: &str = "usable";
```

The key of the part that others can use.
