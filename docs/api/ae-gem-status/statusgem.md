---
title: "StatusGem"
description: "Puts a world on a StatusPage."
kind: "gem"
package: "ae-gem-status"
source: "gems/status/shared/src/lib.rs"
generated: true
---

# StatusGem

```rust
use ae_gem_status::StatusGem;
```

Puts a world on a [`StatusPage`](statuspage.md).

## Fields

### page

[`StatusPage`](statuspage.md)

Where it is shown.

### kind

`&'static str`

What this world is. All worlds of a kind are counted together.

## Traits

`Clone`, `Debug`, `Gem`
