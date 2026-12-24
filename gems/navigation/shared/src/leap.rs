//! Finds jumps and drops at the edges of floors, for those who look for them by themselves.
//!
//! Two tiles that share a jump both find it, each from what physics says, and never from each
//! other. So it does not matter which one is measured first.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use astra_engine::prelude::*;

use super::{Maker, NONE, Raw, SIDE, TileId, WAYS, nearest};
use crate::mark::{How, Link};

/// It looks along every so many rows of cells. Both tiles have the same rows.
const ROWS: i32 = 2;
/// How far out one falls at most, in metres.
const OUT: f32 = 1.6;
/// How much higher than it has to a jump goes at least, in metres.
pub(crate) const HOP: f32 = 0.35;
/// How much higher than that it goes from close to a wall, in metres.
const STEEP: f32 = 0.3;
/// How far apart the places on the way are that need room, in metres.
const APART: f32 = 0.3;

type Cell = [i32; 2];

/// The floors of cells in and around a tile.
struct Columns<'m, 'a> {
    maker: &'m Maker<'a>,
    more: RefCell<HashMap<Cell, Rc<Vec<Raw>>>>,
}

impl Columns<'_, '_> {
    fn at(&self, cell: Cell) -> Rc<Vec<Raw>> {
        if let Some(known) = self.more.borrow().get(&cell) {
            return known.clone();
        }
        let side = SIDE as i32;
        let new = if cell.iter().all(|v| (-1..=side).contains(v)) {
            let i = (cell[1] + 1) * (side + 2) + cell[0] + 1;
            self.maker.columns[i as usize].clone()
        } else {
            let along = |v: i32| (v as f32 + 0.5) * self.maker.size.cell();
            let middle = Vec3::new(along(cell[0]), 0.0, along(cell[1]));
            self.maker.column(middle)
        };
        let new = Rc::new(new);
        self.more.borrow_mut().insert(cell, new.clone());
        new
    }

    /// Whether one can simply walk on from a floor.
    fn goes_on(&self, cell: Cell, a: usize, way: usize) -> bool {
        let side = SIDE as i32;
        let own = self.at(cell);
        if cell.iter().all(|v| (0..side).contains(v)) {
            return own[a].links[way] != NONE;
        }
        let next = self.at(step(cell, way, 1));
        let Some(b) = nearest(&next, own[a].at.y) else {
            return false;
        };
        nearest(&own, next[b].at.y) == Some(a) && self.maker.is_open(&own[a], &next[b])
    }
}

fn step(cell: Cell, way: usize, count: i32) -> Cell {
    [0, 1].map(|i| cell[i] + WAYS[way][i] * count)
}

/// One jump or drop.
struct Leap {
    how: How,
    hop: f32,
    from: Vec3,
    to: Vec3,
    /// Where it begins and ends.
    cells: [Cell; 2],
}

struct Found {
    link: Link,
    from: Vec3,
    /// Along the way that it goes.
    along: i32,
    row: i32,
    way: usize,
}

impl Maker<'_> {
    /// All jumps and drops that begin or end in the tile.
    pub(super) fn leaps(&self, id: TileId) -> Vec<Link> {
        let [far, high, deep] = id.size.leap.map(|v| f32::from(v) / 10.0);
        if far <= 0.0 && deep <= 0.0 {
            return vec![];
        }
        let cell = id.size.cell();
        let most = (id.size.leaps() / cell).ceil() as i32;
        let columns = Columns {
            maker: self,
            more: RefCell::default(),
        };
        let side = SIDE as i32;
        let is_in = |c: Cell| c.iter().all(|v| (0..side).contains(v));
        let mut found: Vec<Found> = Vec::new();
        for (way, [x, _]) in WAYS[..4].iter().enumerate() {
            for row in (0..side).step_by(ROWS as usize) {
                for along in -most - 1..=side + most {
                    let edge = if *x == 0 { [row, along] } else { [along, row] };
                    if !(-1..=most).any(|n| is_in(step(edge, way, n))) {
                        continue;
                    }
                    for a in 0..columns.at(edge).len() {
                        if columns.goes_on(edge, a, way) {
                            continue;
                        }
                        let both = self.leaps_from(&columns, edge, a, way, [far, high, deep]);
                        for leap in both.into_iter().flatten() {
                            if !is_in(leap.cells[0]) && !is_in(leap.cells[1]) {
                                continue;
                            }
                            let whole = |tile: i32, v: i32| {
                                i64::from(tile) * i64::from(side) + i64::from(v)
                            };
                            let kind = way as i64 * 2 + i64::from(leap.how == How::Drop);
                            let height = (f64::from(leap.from.y) / 0.5).round() as i64;
                            found.push(Found {
                                link: Link {
                                    passage: Entity::PLACEHOLDER,
                                    object: Entity::PLACEHOLDER,
                                    spot: [
                                        whole(id.x, edge[0]),
                                        whole(id.z, edge[1]),
                                        height * 8 + kind,
                                    ],
                                    hop: leap.hop,
                                    how: leap.how,
                                    is_back: false,
                                    from: self.corner + leap.from,
                                    to: self.corner + leap.to,
                                    cost: leap.from.distance(leap.to) + 0.5,
                                },
                                from: leap.from,
                                along,
                                row,
                                way,
                            });
                        }
                    }
                }
            }
        }
        // Along a ledge, one every few metres is enough.
        let is_like = |a: &Found, row: i32| {
            found.iter().any(|b| {
                b.row == row
                    && b.way == a.way
                    && b.link.how == a.link.how
                    && b.along.abs_diff(a.along) <= 1
                    && (b.from.y - a.from.y).abs() < 0.6
            })
        };
        let is_needed = |a: &&Found| {
            a.row % (ROWS * 2) == 0 || !(is_like(a, a.row - ROWS) && is_like(a, a.row + ROWS))
        };
        found.iter().filter(is_needed).map(|a| a.link).collect()
    }

    /// The best jump and the best drop over an edge.
    fn leaps_from(
        &self,
        columns: &Columns,
        edge: Cell,
        a: usize,
        way: usize,
        [far, high, deep]: [f32; 3],
    ) -> [Option<Leap>; 2] {
        let cell = self.size.cell();
        let steps = self.size.step().max(0.1);
        let from = columns.at(edge)[a].at;
        let count_of = |v: f32| (v / cell + 0.01).floor() as i32;
        let new = |how, hop, start: Cell, from, end: Cell, to| Leap {
            how,
            hop,
            from,
            to,
            cells: [start, end],
        };
        // Right at a wall it could only jump straight up, so it takes a step back.
        let jump = |start: Cell, from: Vec3, back: i32| {
            (1 + back..=count_of(far)).find_map(|count| {
                let end = step(start, way, count);
                let floors = columns.at(end);
                floors.iter().find_map(|to| {
                    let rise = to.at.y - from.y;
                    let is_new = count > 1 + back || rise > steps;
                    let is_right = is_new && rise <= high && rise >= -1.0;
                    let hop = is_right.then(|| self.hop(from, to.at, high)).flatten()?;
                    Some(new(How::Jump, hop, start, from, end, to.at))
                })
            })
        };
        let jumps = jump(edge, from, 0).or_else(|| {
            let start = step(edge, way, -1);
            let floors = columns.at(start);
            let b = nearest(&floors, from.y)?;
            let is_same = (floors[b].at.y - from.y).abs() < steps;
            let is_joined = is_same && columns.goes_on(start, b, way);
            is_joined.then(|| jump(start, floors[b].at, 1)).flatten()
        });
        let most = if deep > 0.0 { count_of(OUT).max(1) } else { 0 };
        let drops = (1..=most).find_map(|count| {
            let end = step(edge, way, count);
            let floors = columns.at(end);
            floors.iter().find_map(|to| {
                let fall = from.y - to.at.y;
                let is_right = fall > steps && fall <= deep && self.can_fall(from, to.at);
                is_right.then(|| new(How::Drop, HOP, edge, from, end, to.at))
            })
        });
        [jumps, drops]
    }

    /// Whether somebody has room at a place in the air.
    fn is_free(&self, at: Vec3) -> bool {
        let height = f32::from(self.size.height) / 100.0;
        let radius = self.size.radius() - 0.01;
        let place = self.corner + at + Vec3::Y * 0.03;
        self.physics.has_room(place, radius, height, &self.look)
    }

    /// How much higher than it has to one jumps to get over what is between two floors.
    fn hop(&self, from: Vec3, to: Vec3, high: f32) -> Option<f32> {
        let way = to - from;
        let rise = way.y.max(0.0);
        let mut hop = HOP;
        // Close to a block, it has to be above the edge early.
        while rise + hop <= high + HOP + STEEP + 0.01 {
            // The same curve as `cross::Step::jump`, for a gravity of 1.
            let top = rise + hop;
            let speed = (2.0 * top).sqrt();
            let time = speed + (2.0 * (top - way.y)).sqrt();
            let count = ((way.length() + top) / APART).ceil().max(3.0) as u16;
            let is_open = (1..count).all(|i| {
                let t = time * f32::from(i) / f32::from(count);
                let y = speed * t - t * t * 0.5;
                self.is_free(from + way.with_y(0.0) * (t / time) + Vec3::Y * y)
            });
            if is_open {
                return Some(hop);
            }
            hop += 0.3;
        }
        None
    }

    /// Whether one can walk out over an edge, and down from there.
    fn can_fall(&self, from: Vec3, to: Vec3) -> bool {
        let over = to.with_y(from.y);
        let deep = from.y - to.y;
        let count = (deep / 0.8).ceil() as u16;
        self.is_free(from.midpoint(over))
            && (0..count).all(|i| {
                let down = Vec3::Y * (deep * f32::from(i) / f32::from(count.max(1)));
                self.is_free(over - down)
            })
    }
}
