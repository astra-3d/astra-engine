---
title: "AddPart"
description: "Adds kinds of parts to an application."
kind: "trait"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# AddPart

```rust
use astra_engine_client::scene::AddPart;
```

Adds kinds of parts to an application.

## What it needs

### add_part

```rust
fn add_part(&mut self, kind: PartKind) -> &mut Self
```

Adds a kind of part, which scenes can use and the editor offers.

**Parameters**

- `kind`: [`PartKind`](partkind.md)

**Returns** `&mut Self`

### add_offer

```rust
fn add_offer(&mut self, offer: Offer) -> &mut Self
```

Lets the editor offer an object that is made of such parts.

**Parameters**

- `offer`: [`Offer`](offer.md)

**Returns** `&mut Self`
