---
title: "AddScript"
description: "Adds scripts to an application."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/run.rs"
generated: true
---

# AddScript

```rust
use astra_engine::prelude::*;
```

Adds scripts to an application.

## What it needs

### add_script

```rust
fn add_script<S: Script>(&mut self) -> &mut Self
```

Adds a kind of script, which scenes can use and the editor offers.

**Returns** `&mut Self`

### add_scripting

```rust
fn add_scripting(&mut self) -> &mut Self
```

Adds what all scripts need, without a script. Gems that use [`Me`](me.md) or
[`Crowd`](crowd.md) call it, as a project may have no script at all.

**Returns** `&mut Self`
