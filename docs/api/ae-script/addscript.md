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
use astra_engine_client::prelude::*;
```

Adds scripts to an application.

## What it needs

### add_script

```rust
fn add_script<S: Script>(&mut self) -> &mut Self
```

Adds a kind of script, which scenes can use and the editor offers.

**Returns** `&mut Self`
