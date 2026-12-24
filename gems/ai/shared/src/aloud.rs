//! Shows what characters think, for whoever watches them: words for the editor, and lines in the
//! world.

use astra_engine::ecs::name::Name;
use astra_engine::prelude::*;
use astra_engine::script::{Notes, note, sketch};

use crate::danger::Dangers;
use crate::sense::{How, Known, Memory, Senses};
use crate::squad::{Attack, Rank, Ring, Squad, Squads};
use crate::tactics::Post;

const CALM: Hue = Hue::hex(0x8F_C7_FF);
const UNSURE: Hue = Hue::hex(0xFF_C8_4A);
const ALARM: Hue = Hue::hex(0xFF_5A_4F);
const FRIEND: Hue = Hue::hex(0x7B_E0_9A);

fn name_of(world: &World, who: Entity) -> &str {
    world.get::<Name>(who).map_or("somebody", Name::as_str)
}

fn place_of(world: &World, who: Entity) -> Option<Position> {
    let local = world.get::<Transform>(who)?.translation;
    Some(Position::new(*world.get::<Sector>(who)?, local))
}

/// What it knows about somebody, in a few words.
fn words(world: &World, known: &Known, at: Position) -> String {
    let far = (known.place - at).length();
    let who = name_of(world, known.who);
    if known.is_seen && known.is_sure() {
        return format!("sees {who}, {far:.0} m");
    }
    let how = match known.how {
        How::Seen => "saw",
        How::Heard => "heard",
        How::Felt => "felt",
        How::Told => "was told of",
    };
    if known.is_sure() {
        format!("{how} {who} {:.0} s ago", known.age)
    } else {
        format!("{how} something, {:.0} % sure", known.sure * 100.0)
    }
}

/// A slice of a circle at the height of its eyes. It is long only as far as one still sees it in
/// the picture.
fn view(senses: &Senses, at: Position, turn: Quat) -> Vec<[Position; 2]> {
    let eye = at + Vec3::Y * senses.eyes;
    let far = senses.sight.min(200.0);
    let wide = senses.angle.clamp(0.0, 360.0).to_radians();
    let place = |i: u8| {
        let angle = (f32::from(i) / 24.0 - 0.5) * wide;
        let ahead = turn * Vec3::new(angle.sin(), 0.0, -angle.cos());
        eye + ahead * far
    };
    let mut lines: Vec<_> = (0..24).map(|i| [place(i), place(i + 1)]).collect();
    if senses.angle < 360.0 {
        lines.extend([[eye, place(0)], [eye, place(24)]]);
    }
    lines
}

/// A cross on the ground, or where somebody is thought to be.
fn cross(at: Position, size: f32) -> [[Position; 2]; 3] {
    [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| [at + -axis * size, at + axis * size])
}

fn tell(world: &World, who: Entity) {
    let Some(at) = place_of(world, who) else {
        return;
    };
    let draw = |lines: Vec<[Position; 2]>, color| sketch(world, lines, color, 0.0, true);
    if let Some(memory) = world.get::<Memory>(who) {
        let foe = memory.foe(at);
        let unsure = memory.suspicion();
        let color = match (foe, unsure) {
            (Some(_), _) => ALARM,
            (None, Some(_)) => UNSURE,
            _ => CALM,
        };
        let most = foe.or(unsure);
        let text = most.map_or("nobody".into(), |known| words(world, known, at));
        note(world, who, "notices", text);
        if let (Some(senses), Some(own)) = (world.get::<Senses>(who), world.get::<Transform>(who)) {
            draw(view(senses, at, own.rotation), color);
        }
        for known in memory.all() {
            let color = if known.is_sure() { ALARM } else { UNSURE };
            let mut lines = cross(known.place, 0.4).to_vec();
            if known.is_seen {
                lines.push([at, known.place]);
            }
            draw(lines, color);
        }
    }
    let fear = world.get::<Memory>(who).and_then(|memory| memory.fear);
    let threat = fear.and_then(|fear| world.resource::<Dangers>().of(fear).copied());
    if let Some(threat) = threat {
        let left = if threat.left.is_finite() {
            format!(", {:.1} s left", threat.left)
        } else {
            String::new()
        };
        note(
            world,
            who,
            "fears",
            format!("{}{left}", name_of(world, threat.who)),
        );
        let place = |i: u8| {
            let (sin, cos) = (f32::from(i) / 32.0 * std::f32::consts::TAU).sin_cos();
            threat.place + Vec3::new(cos, 0.0, sin) * threat.reach
        };
        draw((0..32).map(|i| [place(i), place(i + 1)]).collect(), ALARM);
    }
    if let Some(squad) = world.get::<Squad>(who) {
        let all = world.resource::<Squads>().members(squad);
        let mates = all.len().saturating_sub(1);
        note(
            world,
            who,
            "squad",
            format!("{}, {mates} others", squad.name()),
        );
        let others = all.iter().filter(|(mate, _)| *mate != who);
        draw(
            others.take(50).map(|(_, place)| [at, *place]).collect(),
            FRIEND,
        );
    }
    let turn = world.get::<Attack>(who).map(|attack| match attack.may {
        true => format!("attacks {}", name_of(world, attack.who)),
        false => "waits for its turn".into(),
    });
    let ring = world
        .get::<Ring>(who)
        .map(|r| format!("surrounds {}", name_of(world, r.who)));
    let rank = world
        .get::<Rank>(who)
        .map(|r| format!("follows {}", name_of(world, r.who)));
    let role = turn.or(ring).or(rank);
    if role.is_some() || world.get::<Squad>(who).is_some() {
        note(world, who, "role", role.unwrap_or_else(|| "none".into()));
    }
    if let Some(place) = world.get::<Post>(who).and_then(Post::place) {
        draw(cross(place + Vec3::Y * 0.1, 0.5).to_vec(), FRIEND);
    }
}

pub(crate) fn think_aloud(world: &World) {
    let Some(notes) = world.get_resource::<Notes>() else {
        return;
    };
    for who in notes.watched() {
        if world.get_entity(*who).is_ok() {
            tell(world, *who);
        }
    }
}
