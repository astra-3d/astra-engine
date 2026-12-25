//! States as cards and arrows.

use std::collections::VecDeque;

use ae_editor::astra::canvas::{Scene, SpatialIndex};
use ae_editor::astra::{Point, Rect, Vec2};
use ae_gem_animation::{Does, Machine, Way};

use crate::edit;

/// The card on which ways begin that can be gone in every state.
pub const EVERY: u64 = 0;
/// The width of a card.
const WIDE: f32 = 160.0;
/// The height of a card.
const HIGH: f32 = 48.0;
/// From one column or row of cards to the next one, if nobody has moved them.
const APART: [f32; 2] = [260.0, 104.0];

/// The card of a state.
pub fn card(state: usize) -> u64 {
    state as u64 + 1
}

/// The state of a card. None for [`EVERY`].
pub fn state(card: u64) -> Option<usize> {
    usize::try_from(card.checked_sub(1)?).ok()
}

/// Where the cards are. Those that nobody has put anywhere come in columns, by how many ways lead
/// to them from the first state.
pub fn places(machine: &Machine) -> (Point, Vec<Point>) {
    let count = machine.states.len();
    let find = |name: &str| machine.states.iter().position(|s| s.name == name);
    let mut depth: Vec<Option<usize>> = vec![None; count];
    let mut waiting = VecDeque::new();
    let every = |w: &&Way| w.from.is_empty();
    let begins = machine
        .ways
        .iter()
        .filter(every)
        .filter_map(|w| find(&w.to));
    for state in [0].into_iter().chain(begins).filter(|s| *s < count) {
        if depth[state].is_none() {
            depth[state] = Some(usize::from(state > 0));
            waiting.push_back(state);
        }
    }
    while let Some(state) = waiting.pop_front() {
        let name = &machine.states[state].name;
        for way in machine.ways.iter().filter(|w| w.from.contains(name)) {
            if let Some(to) = find(&way.to).filter(|to| depth[*to].is_none()) {
                depth[to] = depth[state].map(|d| d + 1);
                waiting.push_back(to);
            }
        }
    }
    let mut rows: Vec<usize> = Vec::new();
    let states = machine.states.iter().zip(depth).map(|(state, depth)| {
        let column = depth.unwrap_or(0);
        rows.resize(rows.len().max(column + 1), 0);
        let row = rows[column];
        rows[column] += 1;
        let [x, y] = state
            .at
            .unwrap_or([column as f32 * APART[0], row as f32 * APART[1]]);
        Point::new(x, y)
    });
    let states: Vec<Point> = states.collect();
    let left = states.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
    let top = states.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let first = Point::new(left.min(1e6), top.min(1e6) - APART[1]);
    let every = machine.at.map_or(first, |[x, y]| Point::new(x, y));
    (every, states)
}

/// Writes down where the cards are, so that a change does not move the others.
pub fn settle(machine: &mut Machine) {
    let (every, states) = places(machine);
    if machine.at.is_none() && machine.ways.iter().any(|w| w.from.is_empty()) {
        machine.at = Some([every.x, every.y]);
    }
    for (state, at) in machine.states.iter_mut().zip(states) {
        state.at = Some([at.x, at.y]);
    }
}

/// What a card stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Where ways begin that can be gone in every state.
    Every,
    State,
    /// A state with others inside.
    Inside,
    Junction,
}

/// A card.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub kind: Kind,
    pub rect: Rect,
    pub title: String,
    /// The movements that it shows.
    pub does: String,
}

/// All ways from one state, or from everywhere, to another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrow {
    pub from: Option<usize>,
    pub to: usize,
}

/// The cards and arrows of a machine.
#[derive(Debug, Default)]
pub struct Cards {
    /// The first one is [`EVERY`].
    pub cards: Vec<Card>,
    /// Each with how many ways it stands for.
    pub arrows: Vec<(Arrow, usize)>,
    index: SpatialIndex,
}

impl Scene for Cards {
    fn index(&self) -> &SpatialIndex {
        &self.index
    }
}

impl Cards {
    pub fn new(machine: &Machine) -> Self {
        let (every, places) = places(machine);
        let mut cards = vec![Card {
            rect: Rect::from_xywh(every.x, every.y, WIDE * 0.7, HIGH * 0.66),
            title: "Every state".into(),
            does: String::new(),
            kind: Kind::Every,
        }];
        cards.extend(machine.states.iter().zip(places).map(|(state, at)| Card {
            rect: match state.does {
                Does::Junction => Rect::from_xywh(at.x, at.y, WIDE * 0.7, HIGH * 0.66),
                _ => Rect::from_xywh(at.x, at.y, WIDE, HIGH),
            },
            title: state.name.clone(),
            does: match &state.does {
                Does::Junction => String::new(),
                Does::Inside(inner) => match inner.states.len() {
                    1 => "1 state inside".into(),
                    count => format!("{count} states inside"),
                },
                does => match edit::motions_of(does)[..] {
                    [] => "Nothing".into(),
                    ref all => all.join(", "),
                },
            },
            kind: match state.does {
                Does::Junction => Kind::Junction,
                Does::Inside(_) => Kind::Inside,
                _ => Kind::State,
            },
        }));
        let mut arrows: Vec<(Arrow, usize)> = Vec::new();
        let find = |name: &str| machine.states.iter().position(|s| s.name == name);
        for way in &machine.ways {
            // What is not there is said by the trouble of the graph.
            let Some(to) = find(&way.to) else { continue };
            let every = way.from.is_empty().then_some(None);
            let from = way.from.iter().filter_map(|f| find(f).map(Some));
            for from in every.into_iter().chain(from).filter(|f| *f != Some(to)) {
                let arrow = Arrow { from, to };
                match arrows.iter_mut().find(|(a, _)| *a == arrow) {
                    Some((_, count)) => *count += 1,
                    None => arrows.push((arrow, 1)),
                }
            }
        }
        let index = SpatialIndex::new((0u64..).zip(cards.iter().map(|c| c.rect)));
        Self {
            cards,
            arrows,
            index,
        }
    }

    /// Where an arrow is, with a function that says where its cards are.
    pub fn line(&self, arrow: Arrow, place: impl Fn(u64) -> Option<Rect>) -> Option<[Point; 2]> {
        let from = place(arrow.from.map_or(EVERY, card))?;
        let to = place(card(arrow.to))?;
        let back = arrow.from.map(|from| Arrow {
            from: Some(arrow.to),
            to: from,
        });
        let has_back = back.is_some_and(|b| self.arrows.iter().any(|(a, _)| *a == b));
        let way = to.center() - from.center();
        let long = way.x.hypot(way.y).max(1e-3);
        // One of two goes at the left of the other, seen along it.
        let aside = if has_back { from.height() * 0.14 } else { 0.0 };
        let aside = Vec2::new(way.y, -way.x) * (aside / long);
        let begin = border(from, from.center() + aside, way);
        let end = border(to, to.center() + aside, way * -1.0);
        Some([begin, end])
    }
}

/// Where a line from inside of a card leaves it.
fn border(card: Rect, inside: Point, way: Vec2) -> Point {
    let reach = |at: f32, low: f32, high: f32, way: f32| {
        if way.abs() < 1e-4 {
            f32::INFINITY
        } else if way > 0.0 {
            (high - at) / way
        } else {
            (low - at) / way
        }
    };
    let x = reach(inside.x, card.x(), card.max.x, way.x);
    let y = reach(inside.y, card.y(), card.max.y, way.y);
    let t = x.min(y);
    if t.is_finite() {
        inside + way * t
    } else {
        inside
    }
}

/// Adds a way from a state, or from everywhere, to another one.
pub fn connect(machine: &mut Machine, arrow: Arrow) {
    let name = |state: usize| machine.states.get(state).map(|s| s.name.clone());
    let from = match arrow.from.map(name) {
        None => Vec::new(),
        Some(Some(from)) => vec![from],
        Some(None) => return,
    };
    let Some(to) = name(arrow.to) else { return };
    settle(machine);
    machine.ways.push(Way {
        from,
        to,
        ..Way::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae_gem_animation::Graph;

    fn layer() -> Machine {
        let text = r#"{ "layers": [{ "states": [{ "name": "A" }, { "name": "B" }, { "name": "C" }],
            "ways": [{ "from": ["A", "B"], "to": "C" }, { "to": "B" }, { "from": ["C"], "to": "A" },
                { "from": ["A"], "to": "C" }] }] }"#;
        Graph::from_text(text).unwrap().layers.remove(0).machine
    }

    #[test]
    fn ways_between_the_same_states_are_one_arrow() {
        let cards = Cards::new(&layer());
        let arrow = |from, to| Arrow { from, to };
        let wanted = [
            (arrow(Some(0), 2), 2),
            (arrow(Some(1), 2), 1),
            (arrow(None, 1), 1),
            (arrow(Some(2), 0), 1),
        ];
        assert_eq!(cards.arrows, wanted);
        let all = &cards.cards;
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| !a.rect.overlaps(b.rect)));
        }
        // They begin and end at the edges, and two that go both ways lie beside each other.
        let place = |id: u64| Some(cards.cards[id as usize].rect);
        let [there, _] = cards.line(arrow(Some(0), 2), place).unwrap();
        let [_, back] = cards.line(arrow(Some(2), 0), place).unwrap();
        let first = cards.cards[1].rect;
        assert!((there.x - first.max.x).abs() < 0.01 || (there.y - first.max.y).abs() < 0.01);
        assert!((there - back).x.hypot((there - back).y) > 5.0);
    }

    #[test]
    fn a_new_way_leaves_the_cards_where_they_are() {
        let mut it = layer();
        let before = places(&it).1;
        connect(&mut it, Arrow { from: None, to: 0 });
        assert!(it.ways[4].from.is_empty() && it.ways[4].to == "A");
        assert_eq!(places(&it).1, before);
    }
}
