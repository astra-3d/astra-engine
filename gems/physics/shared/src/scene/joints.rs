//! The part of a scene that holds bodies together.

use std::f32::consts::TAU;

use crate::{Joint, Link, Motor};
use astra_engine::prelude::*;
use astra_engine::scene::{
    AddPart, Holds, ObjectId, Objects, PartKind, Property, Settings, entity_of,
};

/// The key of the part that holds a body to another one.
pub const JOINT: &str = "joint";

const HINGE: &str = "Hinge";
const BALL: &str = "Ball";
const SOCKET: &str = "Socket";
const SLIDER: &str = "Slider";
const FIXED: &str = "Fixed";
const ROPE: &str = "Rope";
const SPRING: &str = "Spring";

const PROPERTIES: &[Property] = &[
    Property::new(
        "link",
        "Kind",
        "Hinge for doors and wheels, ball for chains, socket for shoulders, slider for drawers. A rope only holds \
         back, and a spring pulls and pushes.",
        Holds::Choice(&[HINGE, BALL, SOCKET, SLIDER, FIXED, ROPE, SPRING]),
    ),
    Property::new(
        "to",
        "Held by",
        "The object that holds it. Without one, it is held by the world.",
        Holds::Object,
    ),
    Property::new(
        "place",
        "Place",
        "Where it is held, seen from the object, before its scale.",
        Holds::Vector([0.0; 3]),
    ),
    Property::new(
        "there",
        "Other end",
        "Seen from what holds it, before its scale. Without an object, seen from the place.",
        Holds::Vector([0.0; 3]),
    )
    .only("link", &[ROPE, SPRING]),
    Property::new(
        "axis",
        "Axis",
        "What it turns around or slides along, seen from the object.",
        Holds::Vector([0.0, 1.0, 0.0]),
    )
    .only("link", &[HINGE, SOCKET, SLIDER]),
    Property::number(
        "swing",
        "Leans",
        "How far the axis can lean to each side.",
        60.0,
        (0.0, 180.0),
        "°",
    )
    .only("link", &[SOCKET]),
    Property::number(
        "twist",
        "Twists",
        "How far it can turn around the axis to each side.",
        30.0,
        (0.0, 180.0),
        "°",
    )
    .only("link", &[SOCKET]),
    Property::number(
        "turn_from",
        "Turns from",
        "How far it turns with the clock. All the way with -180 and 180.",
        -180.0,
        (-180.0, 180.0),
        "°",
    )
    .only("link", &[HINGE]),
    Property::number(
        "turn_to",
        "Turns to",
        "How far it turns against the clock.",
        180.0,
        (-180.0, 180.0),
        "°",
    )
    .only("link", &[HINGE]),
    Property::number(
        "slide_from",
        "Slides from",
        "How far it goes against the axis.",
        0.0,
        (-1e4, 1e4),
        "m",
    )
    .only("link", &[SLIDER]),
    Property::number(
        "slide_to",
        "Slides to",
        "How far it goes along the axis.",
        1.0,
        (-1e4, 1e4),
        "m",
    )
    .only("link", &[SLIDER]),
    Property::number(
        "turn_speed",
        "Motor",
        "How fast its motor turns it. The motor needs a strength too.",
        0.0,
        (-1e5, 1e5),
        "°/s",
    )
    .only("link", &[HINGE]),
    Property::number(
        "slide_speed",
        "Motor",
        "How fast its motor moves it. The motor needs a strength too.",
        0.0,
        (-1e3, 1e3),
        "m/s",
    )
    .only("link", &[SLIDER]),
    Property::number(
        "force",
        "Strength",
        "The most that its motor can do, in N or N·m. Without a speed, it is a brake.",
        0.0,
        (0.0, 1e7),
        "",
    )
    .only("link", &[HINGE, SLIDER]),
    Property::number(
        "length",
        "Length",
        "0 for as long as it is in the scene.",
        0.0,
        (0.0, 1e4),
        "m",
    )
    .only("link", &[ROPE, SPRING]),
    Property::number(
        "stiffness",
        "Stiffness",
        "How hard the spring pulls for each metre.",
        100.0,
        (0.0, 1e7),
        "N/m",
    )
    .only("link", &[SPRING]),
    Property::number(
        "damping",
        "Damping",
        "How quickly it stops to swing.",
        5.0,
        (0.0, 1e6),
        "",
    )
    .only("link", &[SPRING]),
    Property::new(
        "collides",
        "Collide",
        "The two still collide with each other. Things without a body always do.",
        Holds::Switch(false),
    ),
    Property::number(
        "strength",
        "Breaks at",
        "How hard something has to pull to break it. 0 for never.",
        0.0,
        (0.0, 1e9),
        "N",
    ),
];

/// A joint as the scene describes it. [`fasten`] makes the real one, once the other object is
/// there.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Fastened {
    to: Option<ObjectId>,
    joint: Joint,
    /// The real one is not there yet.
    pub is_waiting: bool,
}

impl Fastened {
    fn read(set: &Settings<'_>) -> Self {
        let motor = |speed| {
            let force = set.number("force");
            let speed = set.number(speed);
            (force > 0.0).then_some(Motor { speed, force })
        };
        let range = |a, b| Some([set.number(a), set.number(b)]);
        let link = match set.choice("link") {
            HINGE => Link::Hinge {
                range: range("turn_from", "turn_to"),
                motor: motor("turn_speed"),
            },
            SLIDER => Link::Slider {
                range: range("slide_from", "slide_to"),
                motor: motor("slide_speed"),
            },
            SOCKET => Link::Socket {
                swing: set.number("swing"),
                twist: set.number("twist"),
            },
            FIXED => Link::Fixed,
            ROPE => Link::Rope {
                length: set.number("length"),
            },
            SPRING => Link::Spring {
                length: set.number("length"),
                stiffness: set.number("stiffness"),
                damping: set.number("damping"),
            },
            _ => Link::Ball,
        };
        let strength = set.number("strength");
        let joint = Joint {
            place: set.vector("place").into(),
            axis: set.vector("axis").into(),
            there: set.vector("there").into(),
            collides: set.switch("collides"),
            strength: if strength > 0.0 {
                strength
            } else {
                f32::INFINITY
            },
            ..Joint::new(None, link)
        };
        Self {
            to: set.object("to"),
            joint,
            is_waiting: true,
        }
    }
}

/// Gives entities the joints that the scene describes, once what holds them is there.
pub(crate) fn fasten(
    mut all: Query<(Entity, &mut Fastened)>,
    objects: Objects<'_, '_>,
    mut commands: Commands,
) {
    for (entity, mut fastened) in &mut all {
        if !fastened.is_waiting {
            continue;
        }
        let mut joint = fastened.joint;
        if let Some(to) = fastened.to {
            joint.to = objects.entity(entity, to);
            if joint.to.is_none() {
                continue;
            }
        }
        fastened.is_waiting = false;
        commands.entity(entity).insert(joint);
    }
}

/// Where it is held, what it turns around, and the way to what holds it.
fn outline(world: &World, entity: Entity) -> Vec<Vec<Vec3>> {
    let (Some(fastened), Some(own)) = (
        world.get::<Fastened>(entity),
        world.get::<Transform>(entity),
    ) else {
        return vec![];
    };
    let joint = &fastened.joint;
    let place = joint.place * own.scale;
    let mut lines: Vec<Vec<Vec3>> = [Vec3::X, Vec3::Y, Vec3::Z]
        .map(|way| vec![place - way * 0.06, place + way * 0.06])
        .into();
    let axis = joint.axis.try_normalize().unwrap_or(Vec3::Y);
    match joint.link {
        Link::Hinge { range, .. } => {
            lines.push(vec![place - axis * 0.5, place + axis * 0.5]);
            let (a, b) = axis.any_orthonormal_pair();
            // The part of the circle through which it can turn.
            let [from, to] = range.unwrap_or([-180.0, 180.0]);
            let (from, to) = (from.min(to).to_radians(), from.max(to).to_radians());
            let steps = ((to - from) / TAU * 48.0).ceil().max(1.0);
            let at = |i: u8| {
                let (sin, cos) = (from + (to - from) * f32::from(i) / steps).sin_cos();
                place + (a * cos + b * sin) * 0.3
            };
            let mut arc: Vec<Vec3> = (0..=steps as u8).map(at).collect();
            if to - from < TAU - 1e-3 {
                arc.insert(0, place);
                arc.push(place);
            }
            lines.push(arc);
        }
        Link::Slider { range, .. } => {
            let [from, to] = range.unwrap_or([-0.5, 0.5]);
            lines.push(vec![place + axis * from, place + axis * to]);
        }
        _ => {}
    }
    let is_line = matches!(joint.link, Link::Rope { .. } | Link::Spring { .. });
    let other = fastened.to.and_then(|to| entity_of(world, entity, to));
    let other = other.and_then(|o| Some((world.get::<Sector>(o)?, world.get::<Transform>(o)?)));
    let end = match (other, world.get::<Sector>(entity)) {
        (Some((sector, other)), Some(from)) => {
            let there = if is_line { joint.there } else { Vec3::ZERO };
            let there = other.translation + other.rotation * (there * other.scale);
            let way = sector.way_from(*from) + there - own.translation;
            Some(own.rotation.inverse() * way)
        }
        _ => is_line.then(|| place + own.rotation.inverse() * joint.there),
    };
    lines.extend(end.map(|end| vec![place, end]));
    lines
}

pub(crate) fn add(app: &mut App) {
    let joint = PartKind::with(
        JOINT,
        "Joint",
        "Holds its body, or the one that it is inside of, to another object.",
        PROPERTIES,
        |world, entity, set, _| {
            world.entity_mut(entity).insert(Fastened::read(set));
        },
        |world, entity| {
            world.entity_mut(entity).remove::<(Fastened, Joint)>();
        },
    );
    app.add_part(joint.outlined(outline));
}
