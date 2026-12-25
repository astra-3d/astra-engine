---
title: "SceneOpened"
description: "Said to everybody when another scene was opened, or the same one from its beginning, for Me::listen."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/scenes.rs"
generated: true
---

# SceneOpened

```rust
use astra_engine::prelude::*;
```

Said to everybody when another scene was opened, or the same one from its beginning, for
[`Me::listen`](me.md#listen). Only those that are [kept](me.md#keep) are there to hear it. It has the path.

## Fields

### 0

`String`

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
