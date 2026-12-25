//! The parts of a scene that let objects notice each other.

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Holds, PartKind, Property, Settings};

use crate::{Danger, Director, Relation, Relations, Senses, Side, Squad, Stress, Usable};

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

/// The key of the part that others can use.
pub const USABLE: &str = "usable";

/// The key of the part that says what sides are to each other.
pub const RELATIONS: &str = "relations";

const ENEMIES: &str = "Enemies";
const PEACE: &str = "At peace";
const FRIENDS: &str = "Friends";

const PAIR: &[Property] = &[
    Property::new("one", "One", "A side.", Holds::Text("Guards")),
    Property::new("other", "Other", "Another side.", Holds::Text("Villagers")),
    Property::new(
        "are",
        "Are",
        "Those at peace leave each other alone until somebody makes them angry.",
        Holds::Choice(&[PEACE, FRIENDS, ENEMIES]),
    ),
];

const RELATIONS_PROPERTIES: &[Property] = &[Property::new(
    "pairs",
    "Pairs",
    "Sides that are not here are enemies.",
    Holds::List {
        of: &[Property::new(
            Settings::ITEM,
            "Pair",
            "Two sides, and what they are to each other.",
            Holds::Group(PAIR),
        )],
        default: &[],
    },
)];

const SPOT: &[Property] = &[
    Property::new(
        "at",
        "At",
        "Where one stands, seen from the object, in metres.",
        Holds::Vector([0.0, 0.0, -1.0]),
    ),
    Property::number(
        "turn",
        "Looks",
        "Where one looks there: 0 is where the object looks, and 180 the other way.",
        180.0,
        (-360.0, 360.0),
        "°",
    ),
];

const USABLE_PROPERTIES: &[Property] = &[
    Property::new(
        "for",
        "For",
        "What one can do with it, such as sit. Several words have commas between them.",
        Holds::Text("sit"),
    ),
    Property::new(
        "spots",
        "Places",
        "Each is for one at a time. Without any, one can use it from where it is.",
        Holds::List {
            of: &[Property::new(
                Settings::ITEM,
                "Place",
                "Where one stands, and where one looks.",
                Holds::Group(SPOT),
            )],
            default: &[],
        },
    ),
    Property::new(
        "movement",
        "Movement",
        "What the model of somebody does here, such as Sitting_Idle_Loop, or nothing.",
        Holds::Text(""),
    ),
    Property::number(
        "rests",
        "Rests",
        "How long nobody can have a place again after somebody has left it.",
        0.0,
        (0.0, 3600.0),
        "s",
    ),
];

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

/// A small arrow at each place where one can use it.
fn places(world: &World, entity: Entity) -> Vec<Vec<Vec3>> {
    let (Some(usable), Some(own)) = (world.get::<Usable>(entity), world.get::<Transform>(entity))
    else {
        return vec![];
    };
    // Lines are stretched with the object, and places are not.
    let back = own
        .scale
        .map(|s| if s.abs() < 1e-6 { 1.0 } else { 1.0 / s });
    let arrow = |(at, turn): &(Vec3, f32)| {
        let turn = Quat::from_rotation_y(turn.to_radians());
        let line = [(0.25, 0.0), (0.0, -0.5), (-0.25, 0.0), (0.25, 0.0)];
        let line = line.map(|(x, z)| (*at + turn * Vec3::new(x, 0.02, z)) * back);
        line.to_vec()
    };
    usable.spots().iter().map(arrow).collect()
}

pub(crate) fn add(app: &mut App) {
    let relations = PartKind::new(
        RELATIONS,
        "Relations",
        "Says which sides are friends or leave each other alone. One object of the scene has it.",
        RELATIONS_PROPERTIES,
        |set| {
            let pairs = set.list("pairs").map(|item| {
                let pair = item.group(Settings::ITEM);
                let are = match pair.choice("are") {
                    FRIENDS => Relation::Friends,
                    ENEMIES => Relation::Enemies,
                    _ => Relation::Peace,
                };
                (
                    pair.text("one").to_owned(),
                    pair.text("other").to_owned(),
                    are,
                )
            });
            Relations(pairs.collect())
        },
    );
    let usable = PartKind::new(
        USABLE,
        "Something to use",
        "Behaviours and scripts find it by what it is for, and each user has a place of their own.",
        USABLE_PROPERTIES,
        |set| {
            let mut usable = Usable::new(set.text("for").split(','));
            for item in set.list("spots") {
                let spot = item.group(Settings::ITEM);
                usable = usable.with_spot(spot.vector("at").into(), spot.number("turn"));
            }
            usable.rests = set.number("rests");
            usable.movement = set.text("movement").into();
            usable
        },
    );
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
        .add_part(relations)
        .add_part(usable.outlined(places))
        .add_part(side)
        .add_part(squad)
        .add_part(senses.outlined(outline));
}
