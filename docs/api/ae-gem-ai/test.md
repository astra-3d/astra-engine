---
title: "Test"
description: "Something that has to be so."
kind: "enum"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Test

```rust
use ae_gem_ai::Test;
```

Something that has to be so. The names are those of values, or of [`Fact`](fact.md)s.

## Variants

### Above

It is greater.

- `String`
- [`Much`](much.md)

### Below

It is less.

- `String`
- [`Much`](much.md)

### On

It is not 0, or there is one.

- `String`

### Off

It is 0, or there is none.

- `String`

### Fired

It was fired, see [`Brain::fire`](brain.md#fire).

- `String`

### Any

At least one of these is so.

- [`Vec<Test>`](test.md)

### All

All of these are so. That is only of use inside of [`Any`](test.md#any).

- [`Vec<Test>`](test.md)

### None

None of these is so.

- [`Vec<Test>`](test.md)

## Traits

`Clone`, `Debug`, `Deserialize`, `PartialEq`, `Serialize`
