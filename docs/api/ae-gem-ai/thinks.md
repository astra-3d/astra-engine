---
title: "Thinks"
description: "A script that decides with a plan."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/plans.rs"
generated: true
---

# Thinks

```rust
use ae_gem_ai::Thinks;
```

A script that decides with a plan. Call [`think`](thinks.md#think) in every `fixed_update`.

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
fn think(&mut self, me: &mut Me<'_>)
```

Follows the plan for a tick.

**Parameters**

- `me`: [`&mut Me<'_>`](../ae-script/me.md)
