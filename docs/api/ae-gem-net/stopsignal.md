---
title: "StopSignal"
description: "Notices when the process is asked to stop: by Ctrl+C, and on Unix also by SIGTERM, which is what kill, systemd and containers send."
kind: "resource"
package: "ae-gem-net"
source: "gems/net/shared/src/stop.rs"
generated: true
---

# StopSignal

```rust
use ae_gem_net::StopSignal;
```

Notices when the process is asked to stop: by Ctrl+C, and on Unix also by `SIGTERM`,
which is what `kill`, systemd and containers send.

Whoever asks a second time does not want to wait, and ends the process at once.

## Functions

### listen

```rust
fn listen() -> Result<Self>
```

Starts to listen. From now on the process no longer stops by itself.

#### Errors

If the system does not allow it.

**Returns** `Result<Self>`

### is_asked

```rust
fn is_asked(&self) -> bool
```

Someone has asked.

**Returns** `bool`

## Traits

`Clone`, `Component`, `Debug`, `Resource`
