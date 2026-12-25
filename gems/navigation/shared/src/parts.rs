//! The parts of a scene that tell where one can jump, climb and ride, and where not to go.

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Holds, ObjectId, Objects, PartKind, Property, Settings};

use crate::{Area, Flyer, How, Passage, Traveller};

/// The key of the part for a way that is not simply walked.
pub const PASSAGE: &str = "passage";
/// The key of the part for a box in which one goes less gladly, or not at all.
pub const AREA: &str = "area";
/// The key of the part that tells what a character can do on its way.
pub const TRAVELLER: &str = "traveller";

/// The key of the part for something that finds its way through the air.
pub const FLYER: &str = "flyer";

const FLYER_PROPERTIES: &[Property] = &[
    Property::number(
        "quick",
        "Quickness",
        "How quickly it changes its speed.",
        14.0,
        (0.1, 1000.0),
        "m/s²",
    ),
    Property::number(
        "turns",
        "Turns",
        "How quickly it turns to where it flies. With 0, scripts turn it.",
        300.0,
        (0.0, 3600.0),
        "° in a second",
    ),
];

const JUMP: &str = "Jump";
const DROP: &str = "Drop";
const CLIMB: &str = "Climb";
const DOOR: &str = "Door";
const LIFT: &str = "Lift";

const PASSAGE_PROPERTIES: &[Property] = &[
    Property::new(
        "how",
        "How",
        "Jump over a gap, drop from an edge, climb a ladder, go through a door, or take a lift.",
        Holds::Choice(&[JUMP, DROP, CLIMB, DOOR, LIFT]),
    ),
    Property::new(
        "to",
        "To",
        "Where it ends, seen from the object. Both ends are on the ground, where one can stand.",
        Holds::Vector([0.0, 0.0, -2.0]),
    ),
    Property::new(
        "object",
        "Door or lift",
        "The object that opens or comes. Its script is told who waits.",
        Holds::Object,
    )
    .only("how", &[DOOR, LIFT]),
    Property::new(
        "both",
        "Both ways",
        "One can go back too.",
        Holds::Switch(true),
    )
    .only("how", &[JUMP, CLIMB, DOOR, LIFT]),
    Property::new(
        "open",
        "Open",
        "Turn it off for something that is locked, so that they find another way.",
        Holds::Switch(true),
    ),
    Property::number(
        "cost",
        "Longer",
        "How much longer it seems than it is. With more, other ways are taken first.",
        0.0,
        (0.0, 1e5),
        "m",
    ),
];

const CLOSED: &str = "Closed";

const AREA_PROPERTIES: &[Property] = &[
    Property::new(
        "size",
        "Size",
        "The feet have to be in it.",
        Holds::Vector([4.0, 2.0, 4.0]),
    ),
    Property::new(
        "who",
        "Is",
        "Slow or dangerous, so that they go around it if that is not too far, or closed.",
        Holds::Choice(&["Avoided", CLOSED]),
    ),
    Property::number(
        "cost",
        "Longer",
        "With 3, they go up to three times as far around it.",
        3.0,
        (1.0, 1000.0),
        "×",
    )
    .only("who", &["Avoided"]),
];

const TRAVELLER_PROPERTIES: &[Property] = &[
    Property::new(
        "jumps",
        "Jumps",
        "Over gaps and from edges.",
        Holds::Switch(true),
    ),
    Property::new("climbs", "Climbs", "On ladders.", Holds::Switch(true)),
    Property::new(
        "opens",
        "Opens doors",
        "Or it needs another way.",
        Holds::Switch(true),
    ),
    Property::new("rides", "Takes lifts", "And ferries.", Holds::Switch(true)),
    Property::new(
        "careful",
        "Careful",
        "Goes around areas that are avoided. Nobody goes into closed ones.",
        Holds::Switch(true),
    ),
    Property::number(
        "far",
        "Jumps far",
        "Over gaps and low walls that it finds by itself. With 0 it only takes passages.",
        0.0,
        (0.0, 6.0),
        "m",
    ),
    Property::number(
        "high",
        "Jumps high",
        "How high something is at most onto which or over which it jumps by itself.",
        1.0,
        (0.0, 6.0),
        "m",
    ),
    Property::number(
        "deep",
        "Drops",
        "How deep it jumps down by itself. With 0 it only takes passages.",
        0.0,
        (0.0, 25.0),
        "m",
    ),
];

/// The door or the lift of a passage, until it is there.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Uses(ObjectId);

/// Finds the doors and lifts of passages.
pub(crate) fn connect(
    mut all: Query<(Entity, &Uses, &mut Passage)>,
    objects: Objects<'_, '_>,
    mut commands: Commands,
) {
    for (entity, uses, mut passage) in &mut all {
        if let Some(object) = objects.entity(entity, uses.0) {
            passage.object = Some(object);
            commands.entity(entity).remove::<Uses>();
        }
    }
}

fn passage(set: &Settings<'_>) -> Passage {
    Passage {
        how: match set.choice("how") {
            DROP => How::Drop,
            CLIMB => How::Climb,
            DOOR => How::Door,
            LIFT => How::Lift,
            _ => How::Jump,
        },
        to: set.vector("to").into(),
        is_both: set.switch("both"),
        is_open: set.switch("open"),
        cost: set.number("cost"),
        object: None,
    }
}

/// The way that one takes, with an arrow at each end to which one can go.
fn arrow(world: &World, entity: Entity) -> Vec<Vec<Vec3>> {
    let Some(passage) = world.get::<Passage>(entity) else {
        return vec![];
    };
    let to = passage.to;
    let line = match passage.how {
        How::Jump | How::Drop => {
            let high = if passage.how == How::Jump { 0.35 } else { 0.0 };
            let top = to.y.max(0.0) + high;
            let at = |i: u8| {
                let t = f32::from(i) / 16.0;
                // A curve through both ends that is as high as the jump.
                let bend = 4.0 * (top - to.y * 0.5).max(0.0) * t * (1.0 - t);
                (to * t).with_y(to.y * t + bend)
            };
            (0..=16).map(at).collect()
        }
        How::Climb if to.y >= 0.0 => vec![Vec3::ZERO, Vec3::Y * to.y, to],
        How::Climb => vec![Vec3::ZERO, to.with_y(0.0), to],
        How::Door | How::Lift => vec![Vec3::ZERO, to],
    };
    let head = |tip: Vec3, from: Vec3| {
        let back = (from - tip).normalize_or_zero() * 0.3;
        let aside = back.any_orthogonal_vector().normalize_or_zero() * 0.15;
        vec![tip + back + aside, tip, tip + back - aside]
    };
    let count = line.len();
    let mut lines = vec![head(line[count - 1], line[count - 2])];
    if passage.is_both && passage.how != How::Drop {
        lines.push(head(line[0], line[1]));
    }
    lines.push(line);
    lines
}

fn edges(world: &World, entity: Entity) -> Vec<Vec<Vec3>> {
    let Some(area) = world.get::<Area>(entity) else {
        return vec![];
    };
    let half = area.size * 0.5;
    let corner = |x: f32, y: f32, z: f32| half * Vec3::new(x, y, z);
    let ring = |y: f32| {
        vec![
            corner(-1.0, y, -1.0),
            corner(1.0, y, -1.0),
            corner(1.0, y, 1.0),
            corner(-1.0, y, 1.0),
            corner(-1.0, y, -1.0),
        ]
    };
    let mut lines = vec![ring(-1.0), ring(1.0)];
    for [x, z] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
        lines.push(vec![corner(x, -1.0, z), corner(x, 1.0, z)]);
    }
    if area.is_closed {
        lines.push(vec![corner(-1.0, -1.0, -1.0), corner(1.0, -1.0, 1.0)]);
        lines.push(vec![corner(1.0, -1.0, -1.0), corner(-1.0, -1.0, 1.0)]);
    }
    lines
}

pub(crate) fn add(app: &mut App) {
    let way = PartKind::with(
        PASSAGE,
        "Passage",
        "A way that characters take with a jump, on a ladder, through a door or with a lift.",
        PASSAGE_PROPERTIES,
        |world, entity, set, _| {
            let mut entity = world.entity_mut(entity);
            entity.remove::<Uses>().insert(passage(set));
            if let Some(object) = set.object("object") {
                entity.insert(Uses(object));
            }
        },
        |world, entity| {
            world.entity_mut(entity).remove::<(Uses, Passage)>();
        },
    );
    let area = PartKind::new(
        AREA,
        "Area",
        "A box around which characters go if they can, such as mud, fire or a street.",
        AREA_PROPERTIES,
        |set| Area {
            size: set.vector("size").into(),
            cost: set.number("cost"),
            is_closed: set.choice("who") == CLOSED,
        },
    );
    let traveller = PartKind::new(
        TRAVELLER,
        "Traveller",
        "What a character can do on its way. Without it, it can do everything.",
        TRAVELLER_PROPERTIES,
        |set| Traveller {
            jumps: set.switch("jumps"),
            climbs: set.switch("climbs"),
            opens: set.switch("opens"),
            rides: set.switch("rides"),
            is_careful: set.switch("careful"),
            far: set.number("far"),
            high: set.number("high"),
            deep: set.number("deep"),
        },
    );
    let flyer = PartKind::new(
        FLYER,
        "Flyer",
        "Finds its way through the air, such as a bird or a drone. Scripts and behaviours send it.",
        FLYER_PROPERTIES,
        |set| Flyer {
            quick: set.number("quick"),
            turns: set.number("turns"),
        },
    );
    app.add_part(way.outlined(arrow))
        .add_part(flyer)
        .add_part(area.outlined(edges))
        .add_part(traveller);
}
