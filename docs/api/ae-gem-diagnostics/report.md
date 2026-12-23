---
title: "Report"
description: "The report being collected, and the last one that was finished."
kind: "resource"
package: "ae-gem-diagnostics"
source: "gems/diagnostics/shared/src/lib.rs"
generated: true
---

# Report

```rust
use ae_gem_diagnostics::Report;
```

The report being collected, and the last one that was finished.

## Functions

### last

```rust
fn last(&self) -> Option<Summary>
```

The last finished report.

**Returns** [`Option<Summary>`](summary.md)

## Traits

`Component`, `Debug`, `Default`, `Resource`
