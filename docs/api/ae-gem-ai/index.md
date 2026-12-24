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
to do. A [`Squad`](squad.md) works together, and [`Tactics`](tactics.md) finds cover and good places to stand. A
[`Director`](director.md) decides how many enemies there are, by how the players are doing.

## Network

Nothing replicates or persists. The server decides, and clients see what characters do.

## Structs

| Name | What it is |
|---|---|
| [`AiGem`](aigem.md) | Lets characters notice each other and decide what to do. |
| [`Choice`](choice.md) | One of the plans of [`best`](index.md#best). |
| [`Choice`](choice.md) | One of the plans of [`best`](index.md#best). |
| [`Danger`](danger.md) | Makes everything around an entity dangerous. |
| [`Director`](director.md) | Leads a game by how hard-pressed the players are, the ones with [`Stress`](stress.md). |
| [`Forgotten`](forgotten.md) | Said to the scripts of somebody who has forgotten an enemy that it was sure of. |
| [`Known`](known.md) | What somebody knows about another one. |
| [`Memory`](memory.md) | What somebody with [`Senses`](senses.md) knows about others. |
| [`Mind`](mind.md) | Where a script is in its plan. |
| [`Mind`](mind.md) | Where a script is in its plan. |
| [`Noise`](noise.md) | Something that can be heard. |
| [`Noises`](noises.md) | The noises of this tick. |
| [`Noticed`](noticed.md) | Said to the scripts of somebody who is now sure of an enemy. |
| [`Plan`](plan.md) | A piece of a plan, with all that belongs to it. |
| [`Plan`](plan.md) | A piece of a plan, with all that belongs to it. |
| [`Sense`](sense.md) | The part of [`FixedUpdate`](../ae-app/fixedupdate.md) in which everybody looks around. |
| [`Senses`](senses.md) | What somebody can see and hear. |
| [`Side`](side.md) | On whose side somebody is. |
| [`Squad`](squad.md) | A group that works together: whoever has the same name in it. |
| [`Stress`](stress.md) | How hard-pressed somebody is, from 0 to 1. |
| [`Threat`](threat.md) | A [`Danger`](danger.md) at its place. |

## Enums

| Name | What it is |
|---|---|
| [`Does`](does.md) | How a piece of a plan goes. |
| [`Formation`](formation.md) | How a group walks behind its leader. |
| [`How`](how.md) | How somebody was noticed last. |
| [`Phase`](phase.md) | What a [`Director`](director.md) does at a moment. |

## Traits

| Name | What it is |
|---|---|
| [`Aware`](aware.md) | Noticing others, for [`Me`](../ae-script/me.md). |
| [`AwareOne`](awareone.md) | The same for [`One`](../ae-script/one.md) of a crowd. |
| [`Directs`](directs.md) | Leading a game, for [`Me`](../ae-script/me.md). |
| [`Tactics`](tactics.md) | Working together and choosing good places, for [`Me`](../ae-script/me.md). |
| [`TacticsOne`](tacticsone.md) | The same as [`Tactics`](tactics.md), for [`One`](../ae-script/one.md) of a crowd. |
| [`Thinks`](thinks.md) | A script that decides with a plan. |
| [`ThinksOne`](thinksone.md) | A script that decides with a plan. |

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

### DANGER

```rust
const DANGER: &str = "danger";
```

The key of the part that others run away from.

### DIRECTOR

```rust
const DIRECTOR: &str = "director";
```

The key of the part that decides how hard the game is.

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
