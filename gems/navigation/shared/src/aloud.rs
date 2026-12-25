//! Shows where characters go, for whoever watches them.

use astra_engine::prelude::*;
use astra_engine::script::{Notes, note, sketch};

use crate::fly::Flight;
use crate::goal::Found;
use crate::tile::{LINK, NONE};
use crate::{Destination, Going, How, Paths, Trip, Way};

const ROUTE: Hue = Hue::hex(0xFF_FF_FF);
/// The most cells of a way that are drawn.
const MOST: usize = 1200;

impl Paths {
    /// The way that somebody is on, from their feet to where they go, as far as it is known. For
    /// tools: it follows each step, so it is not for thousands.
    pub fn route(&self, world: &World, who: Entity) -> Option<Vec<Position>> {
        let (trip, way) = (world.get::<Trip>(who)?, world.get::<Way>(who)?);
        if !way.is_for(trip) {
            return None;
        }
        let at = Position::new(
            *world.get::<Sector>(who)?,
            world.get::<Transform>(who)?.translation,
        );
        if let Some(flight) = world.get::<Flight>(who) {
            return Some(flight.route(at));
        }
        let (size, goal) = (way.walk.size?, way.walk.goal?);
        let feet = at + Vec3::Y * -way.walk.leg;
        let mut route = vec![feet];
        if way.going != Going::Walking {
            return Some(route);
        }
        let mut from = feet;
        if let Some(cross) = &way.walk.cross {
            from = cross.link.to;
            route.push(from);
        }
        // In a passage it has no search, and in sight of the goal it needs none.
        let search = way.walk.key.and_then(|key| self.goals.get(&key));
        let (Some(search), Found::Spot(mut spot)) = (search, self.tiles.find(size, from, 3, 1.0))
        else {
            route.push(goal);
            return Some(route);
        };
        for i in 0..MOST {
            let piece = self.tiles.piece(spot)?;
            let field = search.answer(spot.tile, piece, self.tick);
            let Some(Some(field)) = field else { break };
            let arrow = field.ways[usize::from(spot.floor)];
            if arrow == NONE {
                break;
            }
            if arrow >= LINK {
                let tile = self.tiles.get(spot.tile)?;
                let Some((_, _, link)) = tile.starts().nth(usize::from(arrow - LINK)) else {
                    break;
                };
                route.extend([link.from, link.to]);
                let Found::Spot(next) = self.tiles.find(size, link.to, 3, 1.0) else {
                    break;
                };
                spot = next;
                continue;
            }
            let Ok(next) = self.tiles.next(spot, usize::from(arrow)) else {
                break;
            };
            spot = next;
            if i % 3 == 2 {
                route.extend(self.tiles.place(spot));
            }
        }
        route.push(goal);
        Some(route)
    }
}

fn words(world: &World, who: Entity) -> Option<String> {
    let (trip, way) = (world.get::<Trip>(who)?, world.get::<Way>(who)?);
    let what = match trip.to {
        Destination::Place(_) => "to a place",
        Destination::Entity(_) => "after somebody",
    };
    Some(match (way.crossing(), way.going()) {
        (Some((how, _)), _) => match how {
            How::Jump => "jumps",
            How::Drop => "drops down",
            How::Climb => "climbs",
            How::Door => "is at a door",
            How::Lift => "takes a lift",
        }
        .into(),
        (_, Going::Looking) => "looks for a way".into(),
        (_, Going::Walking) => format!("{what}, {:.0} m", way.left()),
        (_, Going::There) => "is there".into(),
        (_, Going::NoWay) => "finds no way".into(),
    })
}

pub(crate) fn think_aloud(world: &World) {
    let Some(notes) = world.get_resource::<Notes>() else {
        return;
    };
    for who in notes.watched() {
        if world.get::<Way>(*who).is_none() {
            continue;
        }
        let text = words(world, *who).unwrap_or_else(|| "nowhere".into());
        note(world, *who, "goes", text);
        if let Some(route) = world.resource::<Paths>().route(world, *who) {
            let up = Vec3::Y * 0.1;
            let lines = route.windows(2).map(|ends| [ends[0] + up, ends[1] + up]);
            sketch(world, lines, ROUTE, 0.0, true);
        }
    }
}
