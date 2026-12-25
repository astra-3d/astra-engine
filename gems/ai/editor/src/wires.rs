//! A behaviour as cards and arrows. A state with others inside of it is a box around them.

use std::collections::VecDeque;

use ae_editor::astra::canvas::{Scene, SpatialIndex};
use ae_editor::astra::{Point, Rect, Vec2};
use ae_gem_ai::mind::{Begins, Behaviour, DEEPEST, Much, Set, Task, Test, Way};

/// The card on which ways begin that can be gone in every state.
pub const EVERY: u64 = 0;
/// The width of a card.
const WIDE: f32 = 184.0;
/// The part of a card or a box with its name.
pub const TITLE: f32 = 32.0;
/// The height of a line below the name.
pub const LINE: f32 = 17.0;
/// The most tasks that a card shows.
const LINES: usize = 4;
/// The room between a box and what is in it.
const PAD: f32 = 26.0;
/// The room between cards that nobody has put anywhere.
const APART: [f32; 2] = [110.0, 40.0];

/// The card of a state.
pub fn card(state: usize) -> u64 {
    state as u64 + 1
}

/// The state of a card. None for [`EVERY`].
pub fn state(card: u64) -> Option<usize> {
    usize::try_from(card.checked_sub(1)?).ok()
}

/// The number of a state.
pub fn find(it: &Behaviour, name: &str) -> Option<usize> {
    it.states.iter().position(|s| s.name == name)
}

/// The states around a state, the nearest first.
pub fn around(it: &Behaviour, state: usize) -> Vec<usize> {
    let mut all = Vec::new();
    let mut at = Some(state);
    while let Some(outer) = at.and_then(|s| find(it, &it.states.get(s)?.inside)) {
        // A file can say that states are inside of each other.
        if all.len() >= DEEPEST || all.contains(&outer) || outer == state {
            break;
        }
        all.push(outer);
        at = Some(outer);
    }
    all
}

/// The states right inside of another one, or the outermost ones.
pub fn inside(it: &Behaviour, outer: Option<usize>) -> Vec<usize> {
    let all = 0..it.states.len();
    all.filter(|s| around(it, *s).first().copied() == outer)
        .collect()
}

/// What a task is about, in a few words.
fn task_words(task: &Task) -> String {
    let texts = task.set.values().filter_map(|set| match set {
        Set::Text(text) if !text.is_empty() => Some(text.clone()),
        _ => None,
    });
    let number = || match task.set.values().next() {
        Some(Set::Number(number)) if task.set.len() == 1 => Some(number.to_string()),
        _ => None,
    };
    let more = texts.reduce(|a, b| format!("{a}, {b}")).or_else(number);
    let ahead = if task.with_next { "+ " } else { "" };
    match more {
        Some(more) => format!("{ahead}{}: {more}", task.what),
        None => format!("{ahead}{}", task.what),
    }
}

fn much_words(much: &Much) -> String {
    match much {
        Much::Fixed(number) => number.to_string(),
        Much::Value(name) => name.clone(),
    }
}

fn test_words(test: &Test) -> String {
    let all = |tests: &[Test], between: &str| {
        let words: Vec<String> = tests.iter().map(test_words).collect();
        words.join(between)
    };
    match test {
        Test::Above(name, than) => format!("{name} > {}", much_words(than)),
        Test::Below(name, than) => format!("{name} < {}", much_words(than)),
        Test::On(name) => name.clone(),
        Test::Off(name) => format!("no {name}"),
        Test::Fired(name) => format!("\u{201c}{name}\u{201d}"),
        Test::Any(tests) => format!("({})", all(tests, " or ")),
        Test::All(tests) => format!("({})", all(tests, ", ")),
        Test::None(tests) => format!("not ({})", all(tests, " or ")),
    }
}

/// When a way is gone, in a few words.
pub fn way_words(way: &Way) -> String {
    if way.when.is_empty() {
        return "when it is over".into();
    }
    let words: Vec<String> = way.when.iter().map(test_words).collect();
    words.join(", ")
}

/// What a state does, one line for each task.
fn lines(it: &Behaviour, state: usize) -> Vec<String> {
    let it = &it.states[state];
    let mut lines: Vec<String> = it.does.iter().take(LINES).map(task_words).collect();
    if it.does.len() > LINES {
        lines[LINES - 1] = format!("and {} more", it.does.len() + 1 - LINES);
    }
    if !it.file.is_empty() {
        lines.push(it.file.clone());
    }
    lines
}

/// How large the states are, and where they are in the one around them.
struct Plan<'a> {
    it: &'a Behaviour,
    /// Seen from the place of each state itself.
    rects: Vec<Rect>,
    places: Vec<Point>,
}

impl Plan<'_> {
    /// Finds out about all states inside of one, the innermost first.
    fn level(&mut self, outer: Option<usize>, depth: usize) -> Option<Rect> {
        let all = inside(self.it, outer);
        if depth > DEEPEST {
            return None;
        }
        for state in &all {
            let high = TITLE + lines(self.it, *state).len() as f32 * LINE;
            let high = if high > TITLE { high + 8.0 } else { high + 6.0 };
            let around = self.level(Some(*state), depth + 1);
            self.rects[*state] = match around {
                None => Rect::from_xywh(0.0, 0.0, WIDE, high),
                Some(r) => Rect::new(
                    r.x() - PAD,
                    r.y() - PAD * 0.6 - high,
                    (r.max.x + PAD).max(r.x() - PAD + WIDE),
                    r.max.y + PAD,
                ),
            };
        }
        self.columns(&all);
        let rects = all.iter().map(|s| {
            let (r, at) = (self.rects[*s], self.places[*s]);
            Rect::from_xywh(r.x() + at.x, r.y() + at.y, r.width(), r.height())
        });
        rects.reduce(Rect::union)
    }

    /// Those that nobody has put anywhere come in columns, by how many ways lead to them from the
    /// first one.
    fn columns(&mut self, all: &[usize]) {
        let it = self.it;
        // Ways from and to what is inside of a state are its own here.
        let here = |name: &String| {
            let state = find(it, name)?;
            let above = [state].into_iter().chain(around(it, state));
            above.into_iter().find(|s| all.contains(s))
        };
        let mut depth: Vec<Option<usize>> = vec![None; it.states.len()];
        let mut order = Vec::new();
        let mut waiting = VecDeque::new();
        let every = it.ways.iter().filter(|w| w.from.is_empty());
        let begins = every.filter_map(|w| here(&w.to)).map(|s| (s, 1));
        let first = all.first().map(|s| (*s, 0));
        for (state, column) in first.into_iter().chain(begins) {
            if depth[state].is_none() {
                depth[state] = Some(column);
                waiting.push_back(state);
            }
        }
        while let Some(state) = waiting.pop_front() {
            order.push(state);
            let own = |w: &&Way| w.from.iter().any(|f| here(f) == Some(state));
            for to in it.ways.iter().filter(own).filter_map(|w| here(&w.to)) {
                if depth[to].is_none() {
                    depth[to] = depth[state].map(|d| d + 1);
                    waiting.push_back(to);
                }
            }
        }
        order.extend(all.iter().filter(|s| depth[**s].is_none()));
        let column = |s: usize| depth[s].unwrap_or(0);
        let count = all.iter().map(|s| column(*s) + 1).max().unwrap_or(0);
        let mut x = 0.0;
        for i in 0..count {
            let (mut y, mut wide) = (0.0, 0.0_f32);
            for state in order.iter().filter(|s| column(**s) == i) {
                let r = self.rects[*state];
                self.places[*state] = match it.states[*state].at {
                    Some([x, y]) => Point::new(x, y),
                    None => Point::new(x - r.x(), y - r.y()),
                };
                y += r.height() + APART[1];
                wide = wide.max(r.width());
            }
            x += wide + APART[0];
        }
    }
}

fn plan(it: &Behaviour) -> (Plan<'_>, Point) {
    let mut plan = Plan {
        it,
        rects: vec![Rect::ZERO; it.states.len()],
        places: vec![Point::ZERO; it.states.len()],
    };
    let all = plan.level(None, 0).unwrap_or(Rect::ZERO);
    let every = it.at.map_or(Point::new(all.x(), all.y() - 72.0), |[x, y]| {
        Point::new(x, y)
    });
    (plan, every)
}

/// Writes down where the cards are, so that a change does not move the others.
pub fn settle(it: &mut Behaviour) {
    let (plan, every) = plan(it);
    let places = plan.places;
    if it.at.is_none() && it.ways.iter().any(|w| w.from.is_empty()) {
        it.at = Some([every.x.round(), every.y.round()]);
    }
    for (state, at) in it.states.iter_mut().zip(places) {
        state.at = Some([at.x.round(), at.y.round()]);
    }
}

/// Where a state is, whatever is around it.
pub fn place(it: &Behaviour, state: usize) -> Point {
    let (plan, _) = plan(it);
    let all = [state].into_iter().chain(around(it, state));
    all.fold(Point::ZERO, |sum, s| {
        let at = plan.places[s];
        Point::new(sum.x + at.x, sum.y + at.y)
    })
}

/// A card, or a box around others.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: u64,
    pub rect: Rect,
    pub title: String,
    /// What it does.
    pub lines: Vec<String>,
    /// How the first state inside of it is chosen.
    pub hint: &'static str,
    /// It is the first one of those beside it.
    pub is_first: bool,
    pub is_box: bool,
    /// The boxes around it, the nearest first.
    pub around: Vec<u64>,
}

/// All ways from one state, or from everywhere, to another one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrow {
    pub from: Option<usize>,
    pub to: usize,
}

/// An arrow with the ways that it stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub arrow: Arrow,
    pub ways: Vec<usize>,
    /// When they are gone.
    pub words: String,
}

/// The cards and arrows of a behaviour.
#[derive(Debug, Default)]
pub struct Cards {
    /// Boxes come before what is in them. The first one is [`EVERY`].
    pub cards: Vec<Card>,
    pub wires: Vec<Wire>,
    /// Which card a state is.
    of: Vec<usize>,
    index: SpatialIndex,
}

impl Scene for Cards {
    fn index(&self) -> &SpatialIndex {
        &self.index
    }
}

/// How the first of several is chosen, if that is not the usual way.
fn hint(begins: Begins) -> &'static str {
    match begins {
        Begins::First => "",
        Begins::Best => "the best",
        Begins::Random => "any",
        Begins::Last => "the last",
    }
}

impl Cards {
    pub fn new(it: &Behaviour) -> Self {
        let (plan, every) = plan(it);
        let mut cards = vec![Card {
            id: EVERY,
            rect: Rect::from_xywh(every.x, every.y, WIDE * 0.7, TITLE),
            title: "Every state".into(),
            lines: Vec::new(),
            hint: hint(it.begins),
            is_first: false,
            is_box: false,
            around: Vec::new(),
        }];
        let mut of = vec![0; it.states.len()];
        let mut waiting: VecDeque<_> = [(None, Point::ZERO)].into();
        while let Some((outer, at)) = waiting.pop_front() {
            for (nth, s) in inside(it, outer).into_iter().enumerate() {
                let (r, own) = (plan.rects[s], plan.places[s]);
                let at = Point::new(at.x + own.x, at.y + own.y);
                of[s] = cards.len();
                cards.push(Card {
                    id: card(s),
                    rect: Rect::from_xywh(r.x() + at.x, r.y() + at.y, r.width(), r.height()),
                    title: it.states[s].name.clone(),
                    lines: lines(it, s),
                    hint: hint(it.states[s].begins),
                    is_first: nth == 0,
                    is_box: !inside(it, Some(s)).is_empty(),
                    around: around(it, s).into_iter().map(card).collect(),
                });
                waiting.push_back((Some(s), at));
            }
        }
        let mut wires: Vec<Wire> = Vec::new();
        for (w, way) in it.ways.iter().enumerate() {
            // What is not there is said by the trouble of the file.
            let Some(to) = find(it, &way.to) else {
                continue;
            };
            let every = way.from.is_empty().then_some(None);
            let from = way.from.iter().filter_map(|f| find(it, f).map(Some));
            for from in every.into_iter().chain(from) {
                let arrow = Arrow { from, to };
                match wires.iter_mut().find(|w| w.arrow == arrow) {
                    Some(wire) => wire.ways.push(w),
                    None => wires.push(Wire {
                        arrow,
                        ways: vec![w],
                        words: way_words(way),
                    }),
                }
            }
        }
        // Without the ones that lead to nothing, a box is found below what is in it.
        let index = SpatialIndex::new(cards.iter().map(|c| (c.id, c.rect)));
        Self {
            cards,
            wires,
            of,
            index,
        }
    }

    /// The card with a number.
    pub fn card(&self, id: u64) -> Option<&Card> {
        match state(id) {
            None => self.cards.first(),
            Some(state) => self.cards.get(*self.of.get(state)?),
        }
    }

    /// Where an arrow is, with a function that says where its cards are in the window.
    pub fn line(
        &self,
        arrow: Arrow,
        zoom: f32,
        place: impl Fn(u64) -> Option<Rect>,
    ) -> Option<Vec<Point>> {
        let ids = [arrow.from.map_or(EVERY, card), card(arrow.to)];
        let [mut from, mut to] = [place(ids[0])?, place(ids[1])?];
        if ids[0] == ids[1] {
            let (right, top) = (from.max.x - 18.0 * zoom, from.y());
            let up = top - 18.0 * zoom;
            return Some(vec![
                Point::new(right - 34.0 * zoom, top),
                Point::new(right - 34.0 * zoom, up),
                Point::new(right, up),
                Point::new(right, top),
            ]);
        }
        // Between a box and what is in it, the arrow is at the name of the box.
        let strip = |r: Rect| Rect::from_xywh(r.x(), r.y(), r.width(), TITLE * zoom);
        if self.card(ids[1])?.around.contains(&ids[0]) {
            from = strip(from);
        } else if self.card(ids[0])?.around.contains(&ids[1]) {
            to = strip(to);
        }
        let has_back = self.has_back(arrow);
        let way = to.center() - from.center();
        let long = way.x.hypot(way.y).max(1e-3);
        // One of two goes at the left of the other, seen along it.
        let aside = if has_back { 9.0 * zoom } else { 0.0 };
        let aside = Vec2::new(way.y, -way.x) * (aside / long);
        let begin = border(from, from.center() + aside, way);
        let end = border(to, to.center() + aside, way * -1.0);
        // Not behind another card, or nobody would see where it goes.
        let is_between = |card: &Card| {
            let is_apart = |id: u64| {
                self.card(id)
                    .is_none_or(|end| !end.around.contains(&card.id))
            };
            !card.is_box
                && !ids.contains(&card.id)
                && ids.into_iter().all(is_apart)
                && place(card.id).is_some_and(|r| crosses(r, begin, end))
        };
        let between: Vec<Rect> = self
            .cards
            .iter()
            .filter(|c| is_between(c))
            .filter_map(|c| place(c.id))
            .collect();
        if between.is_empty() {
            return Some(vec![begin, end]);
        }
        let all = between.iter().copied().fold(from.union(to), Rect::union);
        let room = 16.0 * zoom + aside.x.hypot(aside.y);
        let (from, to) = (from.center() + aside, to.center() + aside);
        Some(if way.y.abs() > way.x.abs() {
            let x = all.x() - room;
            let left = |at: Point, card: Rect| Point::new(card.x(), at.y);
            let [a, b] = [place(ids[0])?, place(ids[1])?];
            vec![
                left(from, a),
                Point::new(x, from.y),
                Point::new(x, to.y),
                left(to, b),
            ]
        } else {
            let y = all.max.y + room;
            let low = |at: Point, card: Rect| Point::new(at.x, card.max.y);
            let [a, b] = [place(ids[0])?, place(ids[1])?];
            vec![
                low(from, a),
                Point::new(from.x, y),
                Point::new(to.x, y),
                low(to, b),
            ]
        })
    }

    /// Whether another arrow goes the other way.
    fn has_back(&self, arrow: Arrow) -> bool {
        let back = arrow.from.map(|from| Arrow {
            from: Some(arrow.to),
            to: from,
        });
        back.is_some_and(|b| self.wires.iter().any(|w| w.arrow == b))
    }

    /// Where the words of an arrow are. Those of two that go there and back are not over each
    /// other.
    pub fn words_at(&self, arrow: Arrow, line: &[Point]) -> Point {
        let half = line.len() / 2;
        let (a, b) = (line[half - 1], line[half]);
        let way = b - a;
        let is_steep = way.y.abs() > way.x.abs();
        let part = match line.len() {
            // Before the first card around which it goes.
            4 if arrow.from != Some(arrow.to) => 0.2,
            _ if self.has_back(arrow) && is_steep => 0.3,
            _ => 0.5,
        };
        a + way * part
    }
}

/// Whether a line goes through a card.
fn crosses(card: Rect, a: Point, b: Point) -> bool {
    let way = b - a;
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for (at, way, low, high) in [
        (a.x, way.x, card.x(), card.max.x),
        (a.y, way.y, card.y(), card.max.y),
    ] {
        if way.abs() < 1e-4 {
            if at < low || at > high {
                return false;
            }
            continue;
        }
        let (one, other) = ((low - at) / way, (high - at) / way);
        from = from.max(one.min(other));
        to = to.min(one.max(other));
    }
    from < to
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

#[cfg(test)]
mod tests {
    use super::*;

    fn guard() -> Behaviour {
        let text = r#"{ "states": [
            { "name": "Calm", "does": [{ "do": "wander", "radius": 8 }] },
            { "name": "Fight" },
            { "name": "Hunt", "inside": "Fight", "does": [{ "do": "go to", "to": "enemy", "speed": 4 }] },
            { "name": "Strike", "inside": "Fight" },
            { "name": "Flee" }
        ], "ways": [
            { "from": ["Calm"], "to": "Fight", "when": [{ "on": "enemy" }] },
            { "from": ["Hunt"], "to": "Strike", "when": [{ "below": ["enemy distance", 1.5] }] },
            { "from": ["Strike"], "to": "Hunt" },
            { "from": ["Strike"], "to": "Flee", "when": [{ "none": [{ "fired": "a" }, { "off": "b" }] }] },
            { "from": ["Hunt"], "to": "Hunt", "when": [{ "fired": "again" }] },
            { "to": "Calm" }
        ] }"#;
        Behaviour::from_text(text).unwrap()
    }

    #[test]
    fn boxes_are_around_what_is_inside_of_them() {
        let cards = Cards::new(&guard());
        let rect = |name: &str| {
            let found = cards.cards.iter().find(|c| c.title == name);
            found.unwrap().rect
        };
        let fight = rect("Fight");
        for name in ["Hunt", "Strike"] {
            assert_eq!(fight.union(rect(name)), fight, "{name}");
        }
        let apart = ["Calm", "Fight", "Flee", "Every state"].map(rect);
        for (i, a) in apart.iter().enumerate() {
            assert!(apart[..i].iter().all(|b| !a.overlaps(*b)));
        }
        assert!(!rect("Hunt").overlaps(rect("Strike")));
        // What is inside is found, and not the box.
        assert_eq!(cards.index().hit(rect("Hunt").center()), Some(card(2)));
    }

    #[test]
    fn what_is_written_down_changes_nothing() {
        let mut it = guard();
        let before = Cards::new(&it);
        settle(&mut it);
        let after = Cards::new(&it);
        for (a, b) in before.cards.iter().zip(&after.cards) {
            assert!((a.rect.min - b.rect.min).x.abs() <= 1.5, "{a:?} {b:?}");
            assert!((a.rect.min - b.rect.min).y.abs() <= 1.5, "{a:?} {b:?}");
        }
        assert_eq!(before.wires, after.wires);
    }

    #[test]
    fn cards_and_arrows_say_what_happens() {
        let cards = Cards::new(&guard());
        assert_eq!(cards.card(card(2)).unwrap().lines, ["go to: enemy"]);
        assert_eq!(cards.card(card(0)).unwrap().lines, ["wander: 8"]);
        let words: Vec<_> = cards.wires.iter().map(|w| &*w.words).collect();
        let wanted = [
            "enemy",
            "enemy distance < 1.5",
            "when it is over",
            "not (\u{201c}a\u{201d} or no b)",
            "\u{201c}again\u{201d}",
            "when it is over",
        ];
        assert_eq!(words, wanted);
        let place = |id: u64| cards.card(id).map(|c| c.rect);
        for wire in &cards.wires {
            assert!(cards.line(wire.arrow, 1.0, place).is_some());
        }
    }

    #[test]
    fn arrows_go_around_the_cards_between_them() {
        let text = r#"{ "states": [{ "name": "A", "at": [0, 0] }, { "name": "B", "at": [0, 100] },
            { "name": "C", "at": [0, 200] }], "ways": [{ "from": ["A"], "to": "C" }, { "from": ["C"], "to": "A" },
            { "from": ["A"], "to": "B" }] }"#;
        let cards = Cards::new(&Behaviour::from_text(text).unwrap());
        let place = |id: u64| cards.card(id).map(|c| c.rect);
        let lines: Vec<_> = (cards.wires.iter())
            .map(|w| cards.line(w.arrow, 1.0, place).unwrap())
            .collect();
        assert_eq!(lines.iter().map(Vec::len).collect::<Vec<_>>(), [4, 4, 2]);
        let middle = place(card(1)).unwrap();
        for line in &lines[..2] {
            assert!(
                line.windows(2).all(|l| !crosses(middle, l[0], l[1])),
                "{line:?}"
            );
        }
        let [there, back] = [0, 1].map(|i| cards.words_at(cards.wires[i].arrow, &lines[i]));
        assert!((there - back).y.abs() > 30.0, "{there:?} {back:?}");
    }

    #[test]
    fn a_file_with_a_mistake_is_shown_too() {
        let text = r#"{ "states": [{ "name": "A", "inside": "B" }, { "name": "B", "inside": "A" },
            { "name": "C", "inside": "C" }, { "name": "D", "inside": "gone" }], "ways": [{ "from": ["X"], "to": "A" }] }"#;
        let mut it = Behaviour::from_text(text).unwrap();
        _ = Cards::new(&it);
        settle(&mut it);
    }
}
