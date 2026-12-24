---
title: "Behaviour"
description: "Characters that patrol, notice, decide and work together."
---

# Behaviour

## States

A guard walks his rounds, or fights, or flees, but never two of them at once. These are states. `states!` names them, and those in braces belong to the one before them:

```rust
use astra_engine_client::prelude::*;

states! {
    pub enum Mood {
        /// Walks from side to side.
        Patrol,
        /// Has seen somebody.
        Fight {
            Chase,
            Strike,
        },
        Flee,
    }
}

script! {
    /// Attacks the player who comes near, and runs away when it is hurt.
    pub struct Guard {
        /// How much it stands.
        life: f32 = 10.0,
        mood: States<Mood>,
        player: Option<Entity>,
    }
}

impl Stateful for Guard {
    type State = Mood;

    fn states(&mut self) -> &mut States<Mood> {
        &mut self.mood
    }

    fn enter(&mut self, state: Mood, me: &mut Me) {
        if state == Mood::Fight {
            log::info!("{} attacks!", me.name());
        }
    }

    fn during(&mut self, state: Mood, me: &mut Me) -> Option<Mood> {
        let far = self.player.map_or(f32::MAX, |p| me.distance_to(p));
        match state {
            Mood::Patrol if far < 8.0 => Some(Mood::Fight),
            // Asked before `Chase` and `Strike`, and so it counts for both.
            Mood::Fight if self.life < 3.0 => Some(Mood::Flee),
            Mood::Fight if far > 15.0 => Some(Mood::Patrol),
            Mood::Chase if far < 1.5 => Some(Mood::Strike),
            Mood::Strike if self.mood.seconds() > 0.6 => Some(Mood::Chase),
            _ => None,
        }
    }
}

impl Script for Guard {
    fn start(&mut self, me: &mut Me) {
        self.player = me.find("Player");
    }

    fn fixed_update(&mut self, me: &mut Me) {
        self.run_states(me);
    }
}
```

- It begins in the first state. Going to `Fight` means going to `Chase`, the first one inside of it.
- `enter` and `leave` happen once, `during` in every tick. `during` gives the next state, or `None` to stay.
- What counts for all states inside of another one is written only once, for the outer one. It is asked first.
- `self.mood.go(Mood::Flee)` changes the state from anywhere, such as when a message arrives.
- `self.mood.is_in(Mood::Fight)`, `.seconds()`, `.seconds_in(Mood::Fight)` and `.before()` tell more.
- For thousands, write `StatefulOne` in place of `Stateful`, with `&mut One`, and call `run_states` in `crowd_update`.
- If the object is destroyed, `leave` is not called.

## Noticing others

The gem for that is called `AiGem`. It needs those for physics and for finding a way:

```rust
use ae_gem_ai::AiGem;
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsGem).add_gem(NavigationGem).add_gem(AiGem);
```

It brings two parts for objects:

- **Side** says who belongs together, with a word such as "Guards". All others are enemies. **Visible** is how well others see it. A script lowers it for somebody who sneaks: `me.set("side", "visible", 0.3)`.
- **Senses** lets it see, hear and remember whoever is on another side. When the object is selected, lines show what it sees.

It is not sure at once: it takes a moment until it knows who that is, and longer from far away. It does not see through walls, and remembers for some seconds where somebody was.

```rust
use ae_gem_ai::{Aware, Noticed};
use ae_gem_navigation::Travels;
use astra_engine_client::prelude::*;

script! {
    /// Hunts whoever it sees, and has a look where it hears something.
    pub struct Watchman {}
}

impl Script for Watchman {
    fn start(&mut self, me: &mut Me) {
        me.listen(|_: &mut Self, me, _: &Noticed| {
            log::info!("{}: Stop!", me.name());
        });
    }

    fn fixed_update(&mut self, me: &mut Me) {
        if let Some(foe) = me.foe() {
            me.go_to(foe.place.local, 4.0);
            if me.has_arrived() && !foe.is_seen {
                // Nobody is there any more.
                me.give_up(foe.who);
            }
        } else if let Some(noise) = me.suspicion() {
            me.go_to(noise.place.local, 1.5);
        }
    }
}
```

| | |
|---|---|
| `me.foe()` | The enemy that matters most: one it is sure of, better seen than remembered, and the nearest |
| `me.suspicion()` | What it has noticed without being sure, such as a noise |
| `me.sees(who)`, `me.known(who)` | Whether it sees somebody now, and all that it knows about them: where, how fast, how long ago |
| `me.make_noise(12.0)` | Others hear this up to 12 m away, and behind walls half as far. Call it for steps, shots and stones that land |
| `me.notice(who)` | Knows somebody at once, such as whoever has hit it |
| `me.give_up(who)` | Forgets somebody |

Scripts are told `Noticed` when they become sure of somebody, and `Forgotten` later. In a crowd all of this is there too, with `AwareOne`.

Measured on an Apple M4: 10,000 who look for one player take 0.3 ms in a tick, and 10,000 in two armies, each of whom knows about ten others, 1.3 ms.
