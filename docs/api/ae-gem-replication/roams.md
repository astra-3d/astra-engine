---
title: "Roams"
description: "An entity with this goes over borders by itself, with what is replicated and what crosses."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/region.rs"
generated: true
---

# Roams

```rust
use ae_gem_replication::Roams;
```

An entity with this goes over borders by itself, with what is replicated and what
[`crosses`](replicate.md#crosses). Without it, it stays in the care of its region
wherever it goes, and is not seen far behind the border.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`
