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
