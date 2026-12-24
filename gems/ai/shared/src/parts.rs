//! The parts of a scene that let objects notice each other.

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Holds, PartKind, Property};

use crate::{Danger, Director, Senses, Side, Squad, Stress};

/// The key of the part that says on whose side an object is.
pub const SIDE: &str = "side";
/// The key of the part that lets an object see and hear.
pub const SENSES: &str = "senses";
/// The key of the part that says with whom an object works together.
pub const SQUAD: &str = "squad";
/// The key of the part that others run away from.
pub const DANGER: &str = "danger";
/// The key of the part that tells a director how a player is doing.
pub const STRESS: &str = "stress";
/// The key of the part that decides how hard the game is.
pub const DIRECTOR: &str = "director";

const DIRECTOR_PROPERTIES: &[Property] = &[
    Property::new(
        "side",
        "Enemies",
        "The side of those that it counts.",
        Holds::Text("Monsters"),
    ),
    Property::number(
        "most",
        "At most",
        "How many enemies there are at a time. For good players up to twice as many.",
        12.0,
        (0.0, 10000.0),
        "",
    ),
    Property::number(
        "rise",
        "Rises",
        "How long it takes until all of them may come.",
        40.0,
        (1.0, 3600.0),
        "s",
    ),
    Property::number(
        "rest",
        "Rests",
        "For how long nobody new comes after the players had enough.",
        15.0,
        (0.0, 3600.0),
        "s",
    ),
    Property::number(
        "enough",
        "Enough",
        "How much stress is enough: 1 is all that somebody can have.",
        0.8,
        (0.05, 1.0),
        "",
    ),
    Property::new(
        "adapts",
        "Adapts",
        "It gets harder for good players, and easier for others.",
        Holds::Switch(true),
    ),
];

const DANGER_PROPERTIES: &[Property] = &[
    Property::number(
        "reach",
        "Reaches",
        "How far around it nobody wants to be.",
        5.0,
        (0.0, 1000.0),
        "m",
    ),
    Property::number(
        "seconds",
        "Lasts",
        "How long it is dangerous, or 0 for always.",
        0.0,
        (0.0, 3600.0),
        "s",
    ),
];

const SIDE_PROPERTIES: &[Property] = &[
    Property::new(
        "name",
        "Side",
        "Whoever has the same word here is a friend, and all others are enemies.",
        Holds::Text("Monsters"),
    ),
    Property::number(
        "visible",
        "Visible",
        "How well others see it: 1 as usual, less for somebody who hides, and 0 never.",
        1.0,
        (0.0, 1.0),
        "",
    ),
];

const SQUAD_PROPERTIES: &[Property] = &[
    Property::new(
        "name",
        "Squad",
        "Whoever has the same word here works together.",
        Holds::Text("Guards"),
    ),
    Property::number(
        "voice",
        "Voice",
        "How far they tell each other whom they see.",
        40.0,
        (0.0, 10000.0),
        "m",
    ),
];

const SENSES_PROPERTIES: &[Property] = &[
    Property::number(
        "sight",
        "Sees",
        "How far it sees. Walls are in the way.",
        20.0,
        (0.0, 1000.0),
        "m",
    ),
    Property::number(
        "angle",
        "Angle",
        "How wide it sees, from the left to the right.",
        110.0,
        (0.0, 360.0),
        "°",
    ),
    Property::number(
        "near",
        "Feels",
        "Whoever comes this near is noticed at once, from behind too.",
        1.5,
        (0.0, 100.0),
        "m",
    ),
    Property::number(
        "eyes",
        "Eyes",
        "How high its eyes are above its middle.",
        0.7,
        (-100.0, 100.0),
        "m",
    ),
    Property::number(
        "doubt",
        "Doubts",
        "How long it looks until it is sure. Far away it takes up to three times as long.",
        0.4,
        (0.0, 60.0),
        "s",
    ),
    Property::number(
        "hearing",
        "Hears",
        "1 as usual, 0 for nothing.",
        1.0,
        (0.0, 10.0),
        "",
    ),
    Property::number(
        "memory",
        "Remembers",
        "For how long it knows where somebody was whom it no longer sees.",
        10.0,
        (0.0, 3600.0),
        "s",
    ),
];

/// Lines around what it sees: a slice of a circle at the height of its eyes, and how near it
/// feels others.
fn outline(world: &World, entity: Entity) -> Vec<Vec<Vec3>> {
    let Some(senses) = world.get::<Senses>(entity) else {
        return vec![];
    };
    let eye = Vec3::Y * senses.eyes;
    let arc = |radius: f32, wide: f32| -> Vec<Vec3> {
        let at = |i: u8| {
            let angle = (f32::from(i) / 48.0 - 0.5) * wide.to_radians();
            eye + Vec3::new(angle.sin(), 0.0, -angle.cos()) * radius
        };
        (0..=48).map(at).collect()
    };
    let mut slice = arc(senses.sight, senses.angle);
    if senses.angle < 360.0 {
        slice.insert(0, eye);
        slice.push(eye);
    }
    vec![slice, arc(senses.near, 360.0)]
}

pub(crate) fn add(app: &mut App) {
    let side = PartKind::new(
        SIDE,
        "Side",
        "Says who are its friends. Those with senses notice whoever is on another side.",
        SIDE_PROPERTIES,
        |set| {
            let mut side = Side::new(set.text("name"));
            side.visible = set.number("visible");
            side
        },
    );
    let senses = PartKind::new(
        SENSES,
        "Senses",
        "Lets it see, hear and remember others. Scripts ask what it knows.",
        SENSES_PROPERTIES,
        |set| Senses {
            sight: set.number("sight"),
            angle: set.number("angle"),
            near: set.number("near"),
            eyes: set.number("eyes"),
            doubt: set.number("doubt"),
            hearing: set.number("hearing"),
            memory: set.number("memory"),
        },
    );
    let squad = PartKind::new(
        SQUAD,
        "Squad",
        "Lets characters work together: they share what they see, and take turns.",
        SQUAD_PROPERTIES,
        |set| {
            let mut squad = Squad::new(set.text("name"));
            squad.voice = set.number("voice");
            squad
        },
    );
    let danger = PartKind::new(
        DANGER,
        "Danger",
        "Characters that see it run away from it, and nobody takes cover near it.",
        DANGER_PROPERTIES,
        |set| match set.number("seconds") {
            0.0 => Danger::new(set.number("reach")),
            seconds => Danger::lasting(set.number("reach"), seconds),
        },
    );
    let stress = PartKind::new(
        STRESS,
        "Stress",
        "Tells a director how hard-pressed a player is, by who is after them.",
        &[],
        |_| Stress::default(),
    );
    let director = PartKind::new(
        DIRECTOR,
        "Director",
        "Lets the tension rise and gives rests. A script asks it how many enemies may come.",
        DIRECTOR_PROPERTIES,
        |set| {
            let mut director = Director::new(set.text("side"));
            director.most = set.number("most") as u32;
            director.rise = set.number("rise");
            director.rest = set.number("rest");
            director.enough = set.number("enough");
            director.adapts = set.switch("adapts");
            director
        },
    );
    app.add_part(stress)
        .add_part(director)
        .add_part(danger)
        .add_part(side)
        .add_part(squad)
        .add_part(senses.outlined(outline));
}
