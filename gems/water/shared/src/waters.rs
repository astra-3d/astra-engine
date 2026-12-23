//! One question for all kinds of water.

use astra_engine::ecs::system::SystemParam;
use astra_engine::prelude::*;

use crate::bodies::Found;
use crate::lake::InLake;
use crate::river::InRiver;
use crate::shallow::Shallow;
use crate::{Bed, Bodies, Body, Moment, Surface, Waves};

/// Which water it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The sea.
    Sea,
    /// The lake with this name in [`Bodies`].
    Lake(Entity),
    /// The river with this name in [`Bodies`].
    River(Entity),
}

/// The water at a place without its waves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calm {
    /// Which water it is.
    pub kind: Kind,
    /// Its height without waves, in metres above 0.
    pub level: f32,
    /// From there down to the bottom, in metres. That of the sea is at most
    /// [`BED_LOWEST`](crate::BED_LOWEST).
    pub depth: f32,
    /// How fast it flows, in metres per second. Without the back and forth of waves.
    pub flow: Vec3,
    /// How white rapids make it, from 0 to 1.
    pub white: f32,
    /// How the level changes along x and z.
    pub slope: [f32; 2],
    /// What waves feel here.
    pub shallow: Shallow,
}

/// The water at a place and a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// Which water it is.
    pub kind: Kind,
    /// The height of its surface with waves, in metres above 0.
    pub height: f32,
    /// Which way is up from the surface.
    pub normal: Vec3,
    /// How fast it flows, in metres per second. Without the back and forth of waves.
    pub flow: Vec3,
    /// How deep it is without waves, in metres.
    pub depth: f32,
    /// Its height without waves.
    pub level: f32,
    /// How white rapids make it, from 0 to 1.
    pub white: f32,
}

/// All water of a world: the sea, lakes and rivers.
///
/// In a system, take [`WaterNow`] as a parameter instead.
#[derive(Clone, Copy, Debug)]
pub struct Waters<'a> {
    /// The waves, and the level of the sea.
    pub waves: &'a Waves,
    /// How deep the sea is.
    pub bed: &'a Bed,
    /// Lakes and rivers.
    pub bodies: &'a Bodies,
}

/// All water, for systems.
#[derive(SystemParam)]
pub struct WaterNow<'w> {
    waves: Res<'w, Waves>,
    bed: Res<'w, Bed>,
    bodies: Res<'w, Bodies>,
    moment: Res<'w, Moment>,
}

impl WaterNow<'_> {
    /// All water, for questions about any moment.
    pub fn waters(&self) -> Waters<'_> {
        Waters {
            waves: &self.waves,
            bed: &self.bed,
            bodies: &self.bodies,
        }
    }

    /// The moment that the world is at.
    pub fn moment(&self) -> Moment {
        *self.moment
    }

    /// [`Waters::at`] for now.
    pub fn at(&self, position: Position) -> Option<Water> {
        self.waters().at(position, *self.moment)
    }

    /// [`Waters::under`] for now.
    pub fn under(&self, position: Position) -> Option<f32> {
        self.waters().under(position, *self.moment)
    }
}

/// Which body rules at a place, to ask it again for places close by.
#[derive(Clone, Copy)]
enum Ruler {
    Sea,
    Lake(u32),
    River(u32),
}

impl Waters<'_> {
    /// The water at a place without its waves, or none on land. The height of `position` does
    /// not matter.
    ///
    /// Where a river meets a lake or the sea, that water rules, and the river only adds its
    /// current.
    pub fn calm(&self, position: Position) -> Option<Calm> {
        self.find(position).map(|(calm, _)| calm)
    }

    fn find(&self, position: Position) -> Option<(Calm, Ruler)> {
        let Found {
            lake,
            river,
            joined,
        } = self.bodies.find(position);
        if let Some((body, place)) = river {
            return Some((self.of_river(body, place), Ruler::River(body)));
        }
        let Some((mut calm, ruler)) = self.standing(position, lake) else {
            let (body, place) = joined?;
            return Some((self.of_river(body, place), Ruler::River(body)));
        };
        if let Some((_, river)) = joined {
            calm.flow = Vec3::new(river.flow.x, 0.0, river.flow.z) * river.share;
            calm.white = river.white * river.share;
        }
        Some((calm, ruler))
    }

    /// The lake that was found at a place, or else the sea.
    fn standing(&self, position: Position, lake: Option<(u32, InLake)>) -> Option<(Calm, Ruler)> {
        let still = Calm {
            kind: Kind::Sea,
            level: self.waves.level(),
            depth: 0.0,
            flow: Vec3::ZERO,
            white: 0.0,
            slope: [0.0; 2],
            shallow: Shallow::DEEP,
        };
        if let Some((body, place)) = lake
            && let Body::Lake(lake) = self.bodies.body(body)
        {
            let calm = Calm {
                kind: Kind::Lake(self.bodies.name(body)),
                level: lake.level(),
                depth: lake.depth_at(place.away),
                shallow: lake.shallow(place),
                ..still
            };
            return Some((calm, Ruler::Lake(body)));
        }
        let depth = self.bed.depth(position, still.level);
        (depth > 0.0).then(|| {
            let shallow = self.bed.shallow(position, still.level);
            let calm = Calm {
                depth,
                shallow,
                ..still
            };
            (calm, Ruler::Sea)
        })
    }

    /// The lake or the sea at a place, whether or not a river is there too.
    pub(crate) fn without_rivers(&self, position: Position) -> Option<Calm> {
        let lake = self.bodies.find(position).lake;
        self.standing(position, lake).map(|(calm, _)| calm)
    }

    fn of_river(&self, body: u32, place: InRiver) -> Calm {
        Calm {
            kind: Kind::River(self.bodies.name(body)),
            level: place.level,
            depth: place.depth,
            flow: place.flow,
            white: place.white,
            slope: place.slope,
            shallow: place.shallow,
        }
    }

    /// The water at a place and a moment, or none on land. The height of `position` does not
    /// matter.
    ///
    /// Waves that run to the shore are part of it, and so is the thin water that they send up
    /// the beach: there, `depth` is 0. Where the crest of a breaking wave hangs over, this is
    /// the highest of the surfaces above each other.
    pub fn at(&self, position: Position, moment: Moment) -> Option<Water> {
        self.look(position, moment, false).map(|(water, _)| water)
    }

    /// The same, and how fast the water itself moves there: with the current, and back and
    /// forth with the waves.
    pub fn moving(&self, position: Position, moment: Moment) -> Option<(Water, Vec3)> {
        self.look(position, moment, true)
    }

    /// What surf makes of the sea at a place, if the open sea has moved its water there from
    /// `back` and lifts it to `surface`. Then how fast it moves the water, if that is asked for.
    fn with_surf(
        &self,
        position: Position,
        moment: Moment,
        (surface, back): (Surface, [f32; 2]),
        moves: bool,
    ) -> (Surface, Vec3) {
        let (waves, bed) = (self.waves, self.bed);
        let (surf, level) = (waves.surf(), waves.level());
        let back = Vec2::from(back);
        let coast = bed.coast(position, level);
        if !surf.is_at(&coast) {
            return (surface, Vec3::ZERO);
        }
        let mut sea = surface.height - level;
        let mut crest = surf.over(bed, position, back, (level, sea), moment);
        let mut back = back;
        if crest.aside != Vec2::ZERO {
            // The water that leans over to here is lifted by the open sea where it comes from.
            let from = position + Vec3::new(-crest.aside.x, 0.0, -crest.aside.y);
            let (there, off, _) = waves.find(from, moment, bed.under(from, level));
            crest.lifted.height += there.height - surface.height;
            sea = there.height - level;
            back = Vec2::from(off) - crest.aside;
        }
        let ahead = coast.towards.normalize_or_zero();
        let at = |off: f32, moment| {
            let out = back + ahead * off;
            let place = position + Vec3::new(out.x, 0.0, out.y);
            surf.lift(&bed.coast(place, level), place, moment, sea)
        };
        const STEP: f32 = 0.2;
        let (here, there) = (at(-STEP, moment), at(STEP, moment));
        let way = (2.0 * STEP + there.aside - here.aside).max(0.1);
        let steep = (there.height - here.height) / way;
        let up = surface.normal / surface.normal.y.max(1e-3);
        let normal = up - Vec3::new(ahead.x, 0.0, ahead.y) * steep;
        let mut motion = Vec3::ZERO;
        if moves {
            const MEANWHILE: u32 = 1 << 17;
            let seconds = Moment(MEANWHILE).seconds() as f32;
            let before = at(0.0, Moment(moment.0.wrapping_sub(MEANWHILE)));
            let place = position + Vec3::new(back.x, 0.0, back.y);
            let (now, wash, film) = surf.with_wash(&bed.coast(place, level), place, moment, sea);
            // All of the water under a wave in shallow water goes along with it.
            let depth = coast.depth.max(0.0) + 0.5;
            let along = (9.81 * depth).sqrt() * (now.height - sea) / (depth + now.height.max(0.0));
            let wave = ahead * along.clamp(-1.5, 2.5);
            let t = (1.0 - coast.depth / 0.5).clamp(0.0, 1.0);
            let beach = t * t * (3.0 - 2.0 * t);
            let horizontal = wave * (1.0 - film * beach) + wash * beach;
            motion = Vec3::new(horizontal.x, 0.0, horizontal.y);
            motion.y = ((now.height - before.height) / seconds).clamp(-2.0, 2.0);
        }
        let surface = Surface {
            height: level + crest.lifted.height,
            normal: normal.normalize(),
        };
        (surface, motion)
    }

    /// The water that has run up a beach.
    fn on_beach(&self, position: Position, moment: Moment) -> Option<(Water, Vec3)> {
        let level = self.waves.level();
        // Most of the land is much higher, and needs no more questions.
        if self.bed.depth(position, level) < -2.5 {
            return None;
        }
        let coast = self.bed.coast(position, level);
        let surf = self.waves.surf();
        if !surf.is_at(&coast) {
            return None;
        }
        let (lifted, dir, _) = surf.with_wash(&coast, position, moment, 0.0);
        surf.is_wet(&coast, &lifted).then(|| {
            (
                Water {
                    kind: Kind::Sea,
                    height: level + lifted.height,
                    normal: Vec3::new(coast.slope.x, 1.0, coast.slope.y).normalize(),
                    flow: Vec3::ZERO,
                    depth: 0.0,
                    level,
                    white: 0.0,
                },
                Vec3::new(dir.x, -dir.dot(coast.slope), dir.y),
            )
        })
    }

    fn look(&self, position: Position, moment: Moment, moves: bool) -> Option<(Water, Vec3)> {
        let Some((calm, ruler)) = self.find(position) else {
            return self.on_beach(position, moment);
        };
        let waves = self.waves;
        let none = Shallow {
            calm: 0.0,
            ..calm.shallow
        };
        let near = |[x, z]: [f32; 2]| position + Vec3::new(x, 0.0, z);
        // The first question is always for the place itself.
        let (surface, motion) = match ruler {
            Ruler::Sea => {
                let under = self.bed.under(position, waves.level());
                let (surface, back, here) = waves.find(position, moment, under);
                let motion = match moves {
                    true => waves.motion(position, back, moment, here),
                    false => Vec3::ZERO,
                };
                let (mut surface, more) = self.with_surf(position, moment, (surface, back), moves);
                // Between two waves, the edge of the sea can be dry.
                surface.height = surface.height.max(waves.level() - calm.depth);
                (surface, motion + more)
            }
            Ruler::Lake(body) => ask(waves, position, moment, moves, |off| {
                if off == [0.0; 2] {
                    return calm.shallow;
                }
                match (self.bodies.in_lake(body, near(off)), self.bodies.body(body)) {
                    (Some(place), Body::Lake(lake)) => lake.shallow(place),
                    _ => none,
                }
            }),
            Ruler::River(body) => ask(waves, position, moment, moves, |off| {
                if off == [0.0; 2] {
                    return calm.shallow;
                }
                let place = self.bodies.in_river(body, near(off));
                place.map_or(none, |place| place.shallow)
            }),
        };
        let mut normal = surface.normal;
        if calm.slope != [0.0; 2] {
            let up = normal / normal.y.max(1e-3);
            normal = (up - Vec3::new(calm.slope[0], 0.0, calm.slope[1])).normalize();
        }
        let water = Water {
            kind: calm.kind,
            height: match ruler {
                Ruler::Sea => surface.height,
                _ => calm.level + (surface.height - waves.level()),
            },
            normal,
            flow: calm.flow,
            depth: calm.depth,
            level: calm.level,
            white: calm.white,
        };
        Some((water, calm.flow + motion))
    }

    /// How many metres a point is under the surface with its waves. None above it, and on
    /// land.
    pub fn under(&self, position: Position, moment: Moment) -> Option<f32> {
        let height = position.local.y;
        // Most points are far above all waves.
        let level = self.calm(position).map(|calm| calm.level);
        let highest = self.waves.highest() + self.waves.surf().highest();
        if height >= level.unwrap_or(self.waves.level()) + highest {
            return None;
        }
        let water = self.at(position, moment)?;
        (height < water.height).then_some(water.height - height)
    }
}

fn ask(
    waves: &Waves,
    position: Position,
    moment: Moment,
    moves: bool,
    under: impl Fn([f32; 2]) -> Shallow,
) -> (crate::Surface, Vec3) {
    if moves {
        waves.moving_surface(position, moment, under)
    } else {
        (waves.surface_over(position, moment, under), Vec3::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::lake::tests::round;
    use crate::{Lake, LakeShape, River, RiverPoint, Sea};

    struct Map {
        waves: Waves,
        bed: Bed,
        bodies: Bodies,
        names: Vec<Entity>,
        /// A river into the sea, and one from the lake into the sea.
        rivers: [River; 2],
        lake: Lake,
    }

    impl Map {
        fn waters(&self) -> Waters<'_> {
            Waters {
                waves: &self.waves,
                bed: &self.bed,
                bodies: &self.bodies,
            }
        }
    }

    const LEVEL: f32 = 0.25;

    /// A slanted coast with land towards x, a lake up there, and two rivers.
    fn map(middle: Sector) -> Map {
        let sea = Sea {
            wind: [12.0, 5.0],
            level: LEVEL,
            ..Sea::default()
        };
        let ground = move |place: Position| {
            let way = place - Position::new(middle, Vec3::ZERO);
            LEVEL + (way.x + way.z * 0.5) * 0.03
        };
        let first = Sector::new(middle.x - 2, middle.z - 2);
        let mut bed = Bed::cook(first, [5, 5], LEVEL, ground).unwrap();
        let shape = LakeShape {
            outline: round([1_000.0, 200.0], 300.0, 120),
            islands: vec![round([1_100.0, 200.0], 40.0, 20)],
            level: 30.0,
            longest: Some(60.0),
            ..LakeShape::default()
        };
        let lake = Lake::new(middle, shape).unwrap();
        let point = |x, y, z| RiverPoint {
            place: Vec3::new(x, y, z),
            width: 25.0,
            depth: 3.0,
            speed: 1.2,
        };
        let one = [
            point(700.0, 24.0, -500.0),
            point(450.0, 9.0, -450.0),
            point(200.0, 0.4, -400.0),
            point(0.0, 0.0, -300.0),
        ];
        let two = [
            point(850.0, 31.0, 200.0),
            point(650.0, 29.5, 230.0),
            point(400.0, 12.0, 100.0),
            point(-100.0, -1.0, 0.0),
        ];
        let in_sea = |place: Position| bed.depth(place, LEVEL) > 0.0;
        let one = River::new(middle, &one).unwrap();
        let one = one.into_water(LEVEL, in_sea).unwrap();
        let two = River::new(middle, &two).unwrap();
        let two = two.into_water(LEVEL, in_sea).unwrap();
        let two = two.out_of_water(30.0, |place| lake.distance(place) > 0.0);
        let rivers = [one, two.unwrap()];
        for river in &rivers {
            let mut line = river.line().map(|at| Position::new(river.sector(), at));
            let mouth = line.find(|at| bed.depth(*at, LEVEL) > 0.0).unwrap();
            bed.shelter(mouth, 600.0);
        }
        let mut world = World::new();
        let names: Vec<Entity> = (0..3).map(|_| world.spawn_empty().id()).collect();
        let mut bodies = Bodies::default();
        bodies.insert(names[0], lake.clone());
        bodies.insert(names[1], rivers[0].clone());
        bodies.insert(names[2], rivers[1].clone());
        Map {
            waves: Waves::of(&sea),
            bed,
            bodies,
            names,
            rivers,
            lake,
        }
    }

    fn moment(seconds: f32) -> Moment {
        Moment::after(Duration::from_secs_f32(seconds))
    }

    #[test]
    fn every_place_has_its_water() {
        let middle = Sector::new(4, -9);
        let map = map(middle);
        let kind = |x, z| {
            let place = Position::new(middle, Vec3::new(x, 0.0, z));
            map.waters().at(place, moment(3.0)).map(|water| water.kind)
        };
        assert_eq!(kind(-400.0, 0.0), Some(Kind::Sea));
        assert_eq!(kind(800.0, 200.0), Some(Kind::Lake(map.names[0])));
        assert_eq!(kind(1_100.0, 200.0), None);
        assert_eq!(kind(450.0, -450.0), Some(Kind::River(map.names[1])));
        assert_eq!(kind(450.0, -300.0), None);
        // The river has a current that is fastest in the middle, and goes down.
        let calm = |z| {
            let place = Position::new(middle, Vec3::new(450.0, 0.0, z));
            map.waters().calm(place).unwrap()
        };
        let (fast, slow) = (calm(-450.0), calm(-439.5));
        assert!(fast.flow.x < -1.2 && fast.flow.y < 0.0, "{fast:?}");
        assert!(slow.flow.length() < fast.flow.length() * 0.5);
        assert!(fast.white > 0.2 && slow.depth < fast.depth * 0.5);
        assert!(fast.slope[0] > 0.02);
        // Where the river is steep, its normal leans down the valley.
        let place = Position::new(middle, Vec3::new(450.0, 0.0, -450.0));
        let normal = map.waters().at(place, moment(3.0)).unwrap().normal;
        assert!((normal.x + fast.slope[0]).abs() < 0.01, "{normal}");
    }

    /// The surface has no step anywhere: not at a shore, not at a mouth and not at a border of
    /// sectors.
    #[test]
    fn waters_meet_without_a_step() {
        let map = map(Sector::new(4, -9));
        let mut met = [false; 2];
        for (i, river) in map.rivers.iter().enumerate() {
            for side in [-0.9, -0.4, 0.0, 0.7] {
                let line: Vec<Vec3> = river.line().collect();
                let mut before: Option<(Position, Water)> = None;
                for pair in line.windows(2) {
                    let ahead = (pair[1] - pair[0]).with_y(0.0).normalize();
                    let across = Vec3::new(-ahead.z, 0.0, ahead.x) * 12.5 * side;
                    let count = ((pair[1] - pair[0]).length() / 0.05).ceil();
                    for k in 0..count as u16 {
                        let point = pair[0].lerp(pair[1], f32::from(k) / count) + across;
                        let place = Position::new(river.sector(), point);
                        let Some(water) = map.waters().at(place, moment(20.0)) else {
                            // At the outer side of a bend.
                            before = None;
                            continue;
                        };
                        if let Some((old_place, old)) = before {
                            let way = (place - old_place).with_y(0.0).length();
                            let step = (water.height - old.height).abs();
                            // The steepest part goes down by 9%, and waves come on top.
                            assert!(step < way * 0.3 + 0.004, "{step} at {point}: {water:?}");
                            met[i] |= old.kind != water.kind;
                        }
                        before = Some((place, water));
                    }
                }
            }
        }
        assert_eq!(met, [true; 2]);
    }

    #[test]
    fn the_current_fades_into_the_sea() {
        let middle = Sector::ORIGIN;
        let map = map(middle);
        let line: Vec<Vec3> = map.rivers[1].line().collect();
        let mut before = f32::INFINITY;
        let mut in_sea = 0;
        for point in line {
            let water = map.waters().calm(Position::new(middle, point)).unwrap();
            if water.kind == Kind::Sea {
                in_sea += 1;
                let speed = water.flow.length();
                assert!(speed <= before + 1e-3, "{speed} {before}");
                assert_eq!(water.level, LEVEL);
                before = speed;
            }
        }
        assert!(in_sea > 5 && before < 0.01, "{in_sea} {before}");
    }

    /// What a client draws from the mesh is what the server says.
    #[test]
    fn the_mesh_has_the_same_water() {
        let map = map(Sector::new(1, 1));
        let waters = map.waters();
        for (mesh, name) in [
            (map.lake.mesh(map.lake.detail()), map.names[0]),
            (waters.river_mesh(&map.rivers[0]), map.names[1]),
            (waters.river_mesh(&map.rivers[1]), map.names[2]),
        ] {
            let (mut same, mut other) = (0, 0);
            for point in &mesh.points {
                let place = Position::new(mesh.sector, point.place);
                // Banks, and both ends of a river, lie on the edge.
                if point.away < 0.1 || (name != map.names[0] && point.along == 0.0) {
                    continue;
                }
                let calm = waters.calm(place).unwrap();
                let is_own = [Kind::Lake(name), Kind::River(name)].contains(&calm.kind);
                if matches!(calm.kind, Kind::River(_)) && !is_own {
                    // The river that comes out of this lake.
                    continue;
                }
                assert!(
                    (point.place.y - calm.level).abs() < 0.03,
                    "{point:?} {calm:?}"
                );
                assert!(
                    (point.depth - calm.depth).abs() < 0.05,
                    "{point:?} {calm:?}"
                );
                assert!((point.calm - calm.shallow.calm).abs() < 0.05);
                assert_eq!(point.reach, calm.shallow.reach);
                if is_own { same += 1 } else { other += 1 }
            }
            assert!(same > 100, "{same} {other}");
            assert_eq!(other > 0, name != map.names[0]);
        }
    }

    #[test]
    fn borders_and_distance_do_not_matter() {
        let near = map(Sector::new(0, 0));
        let away = 64 * 15_300;
        let far = map(Sector::new(away, -away));
        let water = |map: &Map, x: i32, place: Vec3| {
            let sector = Sector::new(map.lake.sector().x + x, map.lake.sector().z);
            let local = place;
            let place = Position { sector, local };
            let water = map.waters().at(place, moment(5.0));
            water.map(|w| (w.height, w.normal, w.flow, w.depth))
        };
        let mut found = 0;
        for i in 0..3_000 {
            let i = i as f32;
            let place = Vec3::new(i * 0.33 - 500.0, 0.0, (i * 0.77) % 900.0 - 450.0);
            for x in [0, 1] {
                assert_eq!(water(&near, x, place), water(&far, x, place));
            }
            // The lake lies on the border between two sectors.
            let [left, right] = [512.0, -512.0].map(|x| place.with_x(x));
            let left = water(&near, 0, left);
            assert_eq!(left, water(&near, 1, right));
            found += usize::from(left.is_some());
        }
        assert!(found > 50, "{found}");
    }

    #[test]
    fn a_point_is_under_the_waves_or_not() {
        let map = map(Sector::ORIGIN);
        let waters = map.waters();
        for i in 0..200 {
            let place = Position::new(Sector::ORIGIN, Vec3::new(-900.0, 0.0, i as f32 * 3.0));
            let height = waters.at(place, moment(1.0)).unwrap().height;
            let under = |y: f32| {
                let local = place.local.with_y(y);
                waters.under(Position { local, ..place }, moment(1.0))
            };
            assert_eq!(under(height + 0.01), None);
            assert!((under(height - 0.01).unwrap() - 0.01).abs() < 1e-4);
            assert!((under(height - 90.0).unwrap() - 90.0).abs() < 1e-3);
            assert_eq!(under(5_000.0), None);
        }
        let in_lake = Position::new(Sector::ORIGIN, Vec3::new(1_000.0, 27.0, 300.0));
        assert!((waters.under(in_lake, moment(1.0)).unwrap() - 3.0).abs() < 1.5);
    }
}
