//! Places in a world without an edge.

use ae_app::{App, FixedLast, Gem, GemInfo, gem_info};
use ae_ecs::prelude::*;
use glam::Vec3;

use crate::Transform;

/// The length of a side of a sector, in metres.
pub const SECTOR_SIZE: f32 = 1024.0;

/// The square of the world that an entity is in. Its [`Transform`] is relative to the
/// middle of the sector, at height 0.
///
/// So numbers stay small, and places are exact to 0.03 mm however far away they are. The
/// [`WorldGem`] moves entities that leave their sector to the next one after each tick.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sector {
    /// Sectors to the right of the middle of the world.
    pub x: i32,
    /// Sectors towards the viewer.
    pub z: i32,
}

impl Sector {
    /// The sector in the middle of the world.
    pub const ORIGIN: Self = Self::new(0, 0);

    /// The sector at these coordinates.
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// The way from the middle of `other` to the middle of this one, in metres. Exact up to
    /// 17 million kilometres.
    pub fn way_from(self, other: Self) -> Vec3 {
        let steps = |a: i32, b: i32| (i64::from(a) - i64::from(b)) as f32 * SECTOR_SIZE;
        Vec3::new(steps(self.x, other.x), 0.0, steps(self.z, other.z))
    }
}

/// A place in the world: a sector, and a place relative to its middle.
///
/// Subtract two to get the way between them. There is no conversion to one large vector on
/// purpose, because that would lose precision far from the middle of the world.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Position {
    /// The sector.
    pub sector: Sector,
    /// Metres from the middle of the sector.
    pub local: Vec3,
}

impl Position {
    /// The place `local` metres from the middle of `sector`, given by the sector it is
    /// really in.
    pub fn new(sector: Sector, local: Vec3) -> Self {
        let mut position = Self { sector, local };
        position.settle();
        position
    }

    /// Changes to the sector that the place is in. Returns whether it was another one.
    fn settle(&mut self) -> bool {
        let x = settle(&mut self.sector.x, &mut self.local.x);
        let z = settle(&mut self.sector.z, &mut self.local.z);
        x || z
    }
}

impl std::ops::Sub for Position {
    type Output = Vec3;

    fn sub(self, other: Self) -> Vec3 {
        // The large part first, so that it cancels out exactly.
        self.sector.way_from(other.sector) + (self.local - other.local)
    }
}

impl std::ops::Add<Vec3> for Position {
    type Output = Self;

    fn add(self, way: Vec3) -> Self {
        Self::new(self.sector, self.local + way)
    }
}

/// Both edges belong to the sector, so that rounding at an edge cannot send something back
/// and forth.
fn settle(sector: &mut i32, local: &mut f32) -> bool {
    if local.abs() <= SECTOR_SIZE / 2.0 || !local.is_finite() {
        return false;
    }
    let steps = (*local / SECTOR_SIZE).round();
    *sector = sector.saturating_add(steps as i32);
    *local -= steps * SECTOR_SIZE;
    true
}

/// Keeps entities in the sector they are in. Every application whose entities move far
/// needs it, on the server too.
///
/// Building it twice does no harm, so other gems can build it as a part of themselves.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorldGem;

/// The part of [`FixedLast`] in which entities change sector. What records places runs
/// after it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Settle;

#[derive(Resource)]
struct IsBuilt;

impl Gem for WorldGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        if !app.world().contains_resource::<IsBuilt>() {
            app.insert_resource(IsBuilt)
                .add_systems(FixedLast, settle_all.in_set(Settle));
        }
    }
}

type Moved = Or<(Changed<Transform>, Changed<Sector>)>;

fn settle_all(mut entities: Query<(&mut Sector, &mut Transform), Moved>) {
    for (mut sector, mut transform) in &mut entities {
        let mut position = Position {
            sector: *sector,
            local: transform.translation,
        };
        if position.settle() {
            *sector = position.sector;
            transform.translation = position.local;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A million kilometres.
    const FAR: Sector = Sector::new(976_563, -976_563);

    #[test]
    fn a_position_is_given_by_the_sector_it_is_in() {
        let position = Position::new(Sector::new(2, 0), Vec3::new(1500.0, 7.0, -600.0));
        assert_eq!(position.sector, Sector::new(3, -1));
        assert_eq!(position.local, Vec3::new(476.0, 7.0, 424.0));
        // Many sectors at once, and the way back.
        let away = position + Vec3::new(-1e6, 0.0, 0.0);
        assert!(away.local.x.abs() <= 512.0);
        assert_eq!(away - position, Vec3::new(-1e6, 0.0, 0.0));
    }

    #[test]
    fn edges_do_not_send_things_back_and_forth() {
        for start in [512.0_f32, -512.0] {
            for x in [start, start.next_up(), start.next_down()] {
                let once = Position::new(Sector::ORIGIN, Vec3::X * x);
                assert_eq!(Position::new(once.sector, once.local), once, "{x}");
            }
        }
    }

    #[test]
    fn small_steps_are_exact_far_away() {
        let step = Vec3::new(0.001, 0.0, 0.0);
        let walk = |sector| {
            let start = Position::new(sector, Vec3::X * 511.5);
            let end = (0..2_000).fold(start, |at, _| at + step);
            (end.sector.x - sector.x, end - start)
        };
        assert_eq!(walk(FAR), walk(Sector::ORIGIN));
        let (sectors, way) = walk(FAR);
        assert_eq!(sectors, 1);
        assert!((way.x - 2.0).abs() < 0.03, "{way}");
    }

    #[test]
    fn values_without_a_place_stay_as_they_are() {
        let position = Position::new(FAR, Vec3::X * f32::INFINITY);
        assert_eq!(position.sector, FAR);
    }

    #[test]
    fn entities_change_sector_after_a_tick() {
        let mut app = App::new();
        app.add_gem(WorldGem);
        let place = Transform::at(Vec3::new(600.0, 0.0, 0.0));
        let entity = app.world_mut().spawn(place).id();
        app.run_ticks(1).unwrap();
        let get = |app: &App| {
            let entity = app.world().entity(entity);
            let transform = entity.get::<Transform>().unwrap();
            (*entity.get::<Sector>().unwrap(), transform.translation.x)
        };
        assert_eq!(get(&app), (Sector::new(1, 0), -424.0));
        app.run_ticks(3).unwrap();
        assert_eq!(get(&app), (Sector::new(1, 0), -424.0));
    }
}
