---
title: "Fields"
description: "What script! knows about a script."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/field.rs"
generated: true
---

# Fields

```rust
use astra_engine_client::script::Fields;
```

What [`script!`](index.md#script) knows about a script. It writes this by itself.

## What it needs

### NAME

```rust
const NAME: &'static str;
```

The name of the type, which scenes remember.

### ABOUT

```rust
const ABOUT: &'static [&'static str];
```

The lines of its comment.

### SOURCE

```rust
const SOURCE: &'static str;
```

The file in which it is written.
