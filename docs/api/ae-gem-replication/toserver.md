---
title: "ToServer"
description: "Sends commands to the server, at the end of the tick."
kind: "resource"
package: "ae-gem-replication"
source: "gems/replication/shared/src/message.rs"
generated: true
---

# ToServer

```rust
use ae_gem_replication::ToServer;
```

Sends commands to the server, at the end of the tick. They arrive once and in the order
in which they are sent. Without a connection, nothing happens.

## Functions

### send

```rust
fn send<T: Serialize + 'static>(&mut self, command: &T)
```

Sends a command.

#### Panics

If the type was not named with [`Replicate::command`](replicate.md#command).

**Parameters**

- `command`: `&T`

## Traits

`Component`, `Debug`, `Default`, `Resource`
