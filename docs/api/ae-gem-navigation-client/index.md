---
title: "ae-gem-navigation-client"
description: "Lets scripts send characters somewhere with ae-gem-navigation."
source: "gems/navigation/client"
generated: true
---

# ae-gem-navigation-client

Lets scripts send characters somewhere, with `ae_gem_navigation`.

```rust
use ae_gem_navigation_client::Travels;
use astra_engine_client::prelude::*;

script! {
    /// Hunts the player, round every corner.
    pub struct Hunter {
        /// How fast it runs.
        speed: f32 = 3.5,
    }
}

impl Script for Hunter {
    fn start(&mut self, me: &mut Me) {
        if let Some(player) = me.find("Player") {
            me.go_after(player, self.speed);
        }
    }
}
```

## Network

Nothing replicates or persists. See `ae_gem_navigation`.

It also has everything of [ae-gem-navigation](../ae-gem-navigation/index.md).

## Structs

| Name | What it is |
|---|---|
| [`NavigationClientGem`](navigationclientgem.md) | [`NavigationGem`](../ae-gem-navigation/navigationgem.md), for scripts. |

## Traits

| Name | What it is |
|---|---|
| [`Travels`](travels.md) | Finding ways, for [`Me`](../ae-script/me.md). |
