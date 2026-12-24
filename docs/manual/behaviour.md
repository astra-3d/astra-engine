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

## Deciding with a plan

States are good for a few clear moods. When somebody has many things to do and some matter more than others, write a plan. It is made of small pieces that are put together:

```rust
use ae_gem_ai::plan::*;
use ae_gem_ai::{Aware, Does, rise};
use ae_gem_navigation::Travels;
use astra_engine_client::prelude::*;

script! {
    /// Guards its place, fights whoever comes, and drinks when it is hurt.
    pub struct Guard {
        /// How much it stands.
        life: f32 = 10.0,
        home: Vec3,
        mind: Mind<Guard>,
    }
}

impl Guard {
    fn chase(&mut self, me: &mut Me) -> Does {
        let Some(foe) = me.foe() else {
            return Does::Failed;
        };
        me.go_to(foe.place.local, 4.0);
        if me.has_arrived() { Does::Done } else { Does::Busy }
    }
}

impl Thinks for Guard {
    fn plan() -> Plan<Self> {
        first([
            all([
                when(|_, me: &mut Me| me.foe().is_some()),
                best([
                    option("fight", |_, _| 0.5, all([
                        run("chase", Self::chase),
                        act("strike", |_, me| log::info!("{} strikes", me.name())),
                        wait(0.8),
                    ])),
                    option("heal", |guard: &mut Self, _| rise(guard.life, 6.0, 0.0), all([
                        wait(2.0),
                        act("drink", |guard: &mut Self, _| guard.life += 5.0),
                    ])),
                ]),
            ]),
            act("go home", |guard: &mut Self, me| me.go_to(guard.home, 1.5)),
        ])
    }

    fn mind(&mut self) -> &mut Mind<Self> {
        &mut self.mind
    }
}

impl Script for Guard {
    fn start(&mut self, me: &mut Me) {
        self.home = me.position();
    }

    fn fixed_update(&mut self, me: &mut Me) {
        self.think(me);
    }
}
```

Every piece is either busy, done, or has failed. Those that hold others decide what that means:

| | |
|---|---|
| `first([..])` | The first that does not fail. It looks from the beginning in each tick, so what matters more comes first and interrupts the rest |
| `all([..])` | One after the other. A `when` that was passed has to stay true |
| `best([option(name, score, plan), ..])` | The one with the highest score. It changes only for something clearly better |
| `together([..])`, `random([..])` | All at the same time, or any one of them |
| `run(name, ..)` | Does something and says `Does::Busy`, `Does::Done` or `Does::Failed` |
| `act(name, ..)`, `when(..)`, `wait(2.0)` | Something short, a question, and a pause |
| `at_most(5.0, ..)`, `rests(3.0, ..)` | Gives up after some seconds, or cannot be done again for some seconds |
| `again(..)`, `always(..)`, `opposite(..)` | Repeats until it fails, never fails, or turns done and failed around |
| `.on_enter(..)`, `.on_leave(..)` | What happens when a piece begins, and when it ends or is interrupted |

`rise(value, low, high)` makes scores: 0 at `low`, 1 at `high`, and between them in between. With `low` above `high` it gets less instead. Multiply several if all of them have to be so.

For thousands, use `plan_one` and `ThinksOne` with `&mut One`, and call `think` in `crowd_update`. Measured on an Apple M4, 10,000 who decide in this way take 0.5 ms in a tick, and 1.2 ms as single scripts.

## Working together

Give characters the part **Squad** with the same word in it, and they work together. By itself, a squad shares whom one of its members sees, as far as they hear each other. `me.known(who)` then says `How::Told`.

For all the rest, a script says what it wants in every tick, as long as it should go on:

```rust
use ae_gem_ai::{Aware, Does, Tactics};
use astra_engine_client::prelude::*;

script! {
    /// Shoots when it is its turn, hides as long as others do, and searches for whoever is gone.
    pub struct Soldier {
        reload: f32,
    }
}

impl Script for Soldier {
    fn fixed_update(&mut self, me: &mut Me) {
        self.reload -= me.delta();
        let Some(foe) = me.foe() else { return };
        if !foe.is_seen && foe.age > 3.0 {
            if me.search(foe.place, 12.0, 3.0) == Does::Done {
                me.give_up(foe.who);
            }
        } else if !me.may_attack(foe.who, 2) {
            me.take_cover(foe.who, 4.5);
        } else if me.take_shot(foe.who, 4.0, 15.0, 4.0) == Does::Done && self.reload <= 0.0 {
            self.reload = 0.5;
            me.make_noise(30.0);
        }
    }
}
```

| | |
|---|---|
| `me.may_attack(who, 2)` | Whether it is its turn. At most two of a squad attack at the same time, and after 3 s others may |
| `me.take_cover(who, speed)` | Goes behind something that hides it, each of a squad somewhere else |
| `me.fight_from_cover(who, near, far, speed, rises)` | Goes behind something low, crouches there, and stands up to shoot as long as `rises` is true |
| `me.dodge(speed)` | Runs away from the danger that it has noticed, behind something or far enough |
| `me.take_shot(who, near, far, speed)` | Goes to the nearest place from which it can shoot, between two distances |
| `me.surround(who, radius, speed)` | Around somebody, with the same room between all who do it |
| `me.follow(who, formation, gap, speed)` | Behind a leader as a `Wedge`, `Column`, `Line` or `Circle` |
| `me.search(place, radius, speed)` | First to the place, and then behind the things around it. Done after six places |
| `me.mates()` | The others of its squad |

Most of them answer with `Does`, so they fit into a plan: `run("hide", |guard, me| me.take_cover(foe, 4.5))`. They go by what the character knows, and not by where the enemy really is. Behind low cover they crouch by themselves. `me.crouch()` does the same without cover: say it in every tick, and it stands up once there is room above it. The part **Character** sets how low that is. Make low walls some 15 cm higher than a crouched head, such as 1.25 m for somebody of 1.8 m. Otherwise hardly any place behind them hides anybody.

### Danger

An object with the part **Danger** is something to run away from, such as a fire. A script makes one with `me.be_dangerous(5.0, 3.0)`, for a grenade that goes off after 3 s. Whoever sees it knows of it, and `me.danger()` tells what it is and how much time is left. Put this at the top of a plan:

```rust
use ae_gem_ai::plan::*;
use ae_gem_ai::{Aware, Tactics};
use astra_engine_client::prelude::*;

fn runs_from_danger<S: Script>() -> Plan<S> {
    all([
        when(|_: &mut S, me: &mut Me| me.danger().is_some()),
        run("takes cover from it", |_: &mut S, me: &mut Me| me.dodge(6.0)),
    ])
}
```

A wall between it and the danger is enough. Nobody chooses cover or a place to shoot from where it is dangerous. The part hurts nobody by itself: that is up to your script.

In a crowd, use `TacticsOne`. Measured on an Apple M4, a whole tick with physics takes 10.0 ms for 10,000 in squads of eight who shoot and hide among houses, and 1.4 ms for 1,000 (`cargo bench -p ae-gem-ai --bench tactics`).

Complete guards, who patrol, sense, decide with a plan, take turns, hide, shoot and search, are measured by `cargo bench -p ae-gem-ai --bench guards`. On an Apple M4, a whole tick with physics takes 10.8 ms for 10,000 of them when nearly all fight, 5.5 ms for 5,000 and 1.4 ms for 1,000. In 99 of 100 ticks it stays below 14.5, 7.4 and 2.7 ms.

## Leading the game

A **Director** decides how hard the game is at a moment. It lets more and more enemies come, until the players have had enough. Then it gives them a rest, and begins again. If they had enough too soon, fewer come the next time. If nothing troubles them, more do.

1. Give the player the part **Stress**. It rises while enemies near by see the player, and falls when nobody does. Your script adds to it when something bad happens, with `me.add_stress(0.2)`.
2. Give the enemies the part **Side** with one name, and **Senses**.
3. Give an object the part **Director**, with the name of that side, and a script that makes the enemies:

```rust
use ae_gem_ai::{Directs, Phase};
use astra_engine_client::prelude::*;

script! {
    pub struct Lair {
        monster: Pattern = Pattern::NONE,
    }
}

impl Script for Lair {
    fn start(&mut self, me: &mut Me) {
        me.every(0.5, |lair: &mut Self, me| {
            if me.room_for_more() > 0
                && let Some(place) = me.hidden_place(12.0, 28.0)
            {
                me.spawn_pattern(&lair.monster, place - Position::default() + Vec3::Y);
            }
        });
        // Here you could change the music.
        me.listen(|_: &mut Self, me, phase: &Phase| {
            if *phase == Phase::Rest {
                me.note("director", "time to breathe");
            }
        });
    }
}
```

`me.hidden_place(near, far)` finds a place that no player can see and from where one can walk to them. In an open field there is none, so put up some walls. Do not ask in every tick.

On an Apple M4, a director and the stress of four players add less than 0.1 ms to a tick with 10,000 enemies. A hidden place takes 0.4 ms within 20 m, and 1.5 ms within 40 m (`cargo bench -p ae-gem-ai --bench director`).

`scenes/ambush.ascene` in the example project is a small game with a director. Its script is `lair.rs`, and `crates/ae-editor/tests/ambush.rs` plays it.

## Seeing what they think

Click a character in the running game with `Alt` held, and the editor shows why it does what it does. [The editor](editor.md#what-a-character-thinks) tells what the card and the lines mean.

## A scene that uses all of it

`scenes/patrol.ascene` in the example project has five guards and an intruder. A captain walks rounds with two others behind, one guard goes over a roof by a ladder and jumps down where it likes, and one opens a door. They shoot over low walls, duck behind them, and run from grenades. The intruder finds its own way until you steer it with `W` `A` `S` `D`. Then you throw grenades with the left mouse button. Who runs with `Shift` is heard.

| Script | Shows |
|---|---|
| `sentry.rs` | A plan with scores, senses, a squad with turns, cover, searching, rounds and a formation |
| `intruder.rs` | Rounds, steering, and noise |
| `grenade.rs` | Danger that others run from, and walls that protect from it |
| `door.rs` | A door that opens for whoever wants to get through |

`crates/ae-editor/tests/patrol.rs` plays it.
