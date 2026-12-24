//! Every script in this folder. The editor writes this file, so do not change it.

use astra_engine_client::prelude::*;

#[path = "bolt.rs"]
pub mod bolt;
#[path = "bookmark.rs"]
pub mod bookmark;
#[path = "chaser.rs"]
pub mod chaser;
#[path = "coin.rs"]
pub mod coin;
#[path = "coin_gate.rs"]
pub mod coin_gate;
#[path = "defender.rs"]
pub mod defender;
#[path = "dodgem.rs"]
pub mod dodgem;
#[path = "door.rs"]
pub mod door;
#[path = "draggable.rs"]
pub mod draggable;
#[path = "explorer.rs"]
pub mod explorer;
#[path = "first_person.rs"]
pub mod first_person;
#[path = "follow_camera.rs"]
pub mod follow_camera;
#[path = "goal.rs"]
pub mod goal;
#[path = "greeter.rs"]
pub mod greeter;
#[path = "grenade.rs"]
pub mod grenade;
#[path = "guard.rs"]
pub mod guard;
#[path = "hero.rs"]
pub mod hero;
#[path = "horde.rs"]
pub mod horde;
#[path = "hud.rs"]
pub mod hud;
#[path = "intruder.rs"]
pub mod intruder;
#[path = "lair.rs"]
pub mod lair;
#[path = "lantern.rs"]
pub mod lantern;
#[path = "lookout.rs"]
pub mod lookout;
#[path = "monster.rs"]
pub mod monster;
#[path = "mood.rs"]
pub mod mood;
#[path = "mover.rs"]
pub mod mover;
#[path = "sentry.rs"]
pub mod sentry;
#[path = "siege.rs"]
pub mod siege;
#[path = "spin.rs"]
pub mod spin;
#[path = "stroller.rs"]
pub mod stroller;
#[path = "teller.rs"]
pub mod teller;
#[path = "toy.rs"]
pub mod toy;
#[path = "trampoline.rs"]
pub mod trampoline;
#[path = "walker.rs"]
pub mod walker;

/// Adds all of them to the game.
pub fn add(app: &mut App) {
    app.add_script::<bolt::Bolt>();
    app.add_script::<bookmark::Bookmark>();
    app.add_script::<chaser::Chaser>();
    app.add_script::<coin::Coin>();
    app.add_script::<coin_gate::CoinGate>();
    app.add_script::<defender::Defender>();
    app.add_script::<dodgem::Dodgem>();
    app.add_script::<door::Door>();
    app.add_script::<draggable::Draggable>();
    app.add_script::<explorer::Explorer>();
    app.add_script::<first_person::FirstPerson>();
    app.add_script::<follow_camera::FollowCamera>();
    app.add_script::<goal::Goal>();
    app.add_script::<grenade::Grenade>();
    app.add_script::<greeter::Greeter>();
    app.add_script::<guard::Guard>();
    app.add_script::<hero::Hero>();
    app.add_script::<horde::Horde>();
    app.add_script::<hud::Hud>();
    app.add_script::<intruder::Intruder>();
    app.add_script::<lair::Lair>();
    app.add_script::<lantern::Lantern>();
    app.add_script::<lookout::Lookout>();
    app.add_script::<monster::Monster>();
    app.add_script::<mood::Mood>();
    app.add_script::<mover::Mover>();
    app.add_script::<sentry::Sentry>();
    app.add_script::<siege::Siege>();
    app.add_script::<spin::Spin>();
    app.add_script::<stroller::Stroller>();
    app.add_script::<teller::Teller>();
    app.add_script::<toy::Toy>();
    app.add_script::<trampoline::Trampoline>();
    app.add_script::<walker::Walker>();
}
