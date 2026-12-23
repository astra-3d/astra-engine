---
title: "ae-gem-status"
description: "A gem with a page that says how a server is doing."
source: "gems/status/shared"
generated: true
---

# ae-gem-status

A page that says how a server is doing, for the programs that watch over it.

- `/health` answers 200 while the server runs, and 503 when none of its worlds has done a
  tick for five seconds. Systems that restart a server that hangs ask for this.
- `/metrics` has numbers in the text format of Prometheus.

```rust
use ae_gem_status::{StatusGem, StatusPage};
use astra_engine::prelude::*;

let page = StatusPage::listen(([127, 0, 0, 1], 9100).into()).unwrap();
App::new().add_gem(StatusGem { page, kind: "town" }).run();
```

With many worlds, each gets the gem with a clone of the same page. Worlds of one kind are
counted together, so rooms that come and go do not make the list longer.

The page has no password and no encryption. It belongs on an address that only the own
computer or a private network can reach. It never says who plays.

## Network

Nothing here replicates or persists.

## Structs

| Name | What it is |
|---|---|
| [`StatusGem`](statusgem.md) | Puts a world on a [`StatusPage`](statuspage.md). |
| [`StatusPage`](statuspage.md) | A small web server with one thread. |
