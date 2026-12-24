---
title: "ThinksOne"
description: "A script that decides with a plan."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/plans.rs"
generated: true
---

# ThinksOne

```rust
use ae_gem_ai::ThinksOne;
```

A script that decides with a plan. Call [`think`](thinksone.md#think) in every `crowd_update`.

## What it needs

### plan

```rust
fn plan() -> Plan<Self>
```

What it tries, and in which order. All scripts of this kind share it, so it is
made once.

**Returns** [`Plan<Self>`](plan.md)

### mind

```rust
fn mind(&mut self) -> &mut Mind<Self>
```

The field that remembers where it is in the plan.

**Returns** [`&mut Mind<Self>`](mind.md)

## What it has

### think

```rust
fn think(&mut self, me: &mut One<'_>)
```

Follows the plan for a tick.

**Parameters**

- `me`: [`&mut One<'_>`](../ae-script/one.md)
