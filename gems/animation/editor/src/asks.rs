//! The conditions of a way: what is asked about values, the time, states inside, moments that go
//! on, and several of these together.

use ae_editor::astra::ui::Element;
use ae_editor::astra::widgets::Flex;
use ae_editor::kit::{self, icons};
use ae_gem_animation::{Graph, Test};

use crate::fields::{bind, number, one_of, row};
use crate::open::Open;
use crate::place::Place;

/// How deep conditions can be inside of others here.
const DEEP: usize = 6;
const FAR: [f64; 2] = [-10_000.0, 10_000.0];

const SECONDS: &str = "Seconds in the state";
const INSIDE: &str = "State inside";
const DURING: &str = "Moment that goes on";
const SEVERAL: &str = "Several conditions";

/// What can be asked about a value.
const VALUE: &[&str] = &[
    "is more than",
    "is less than",
    "is on",
    "is off",
    "is fired",
    "is not more than",
    "is not less than",
    "is not fired",
];
const TIME: &[&str] = &["at least", "less than"];
const IS: &[&str] = &["is", "is not"];
const GOES: &[&str] = &["goes on", "does not go on"];
const GROUP: &[&str] = &["One of these", "All of these", "None of these"];

/// A condition, by its way and by its places in those around it.
#[derive(Clone, Copy)]
struct At {
    place: Place,
    way: usize,
    path: [usize; DEEP],
    depth: usize,
}

/// A test without the "not" around it, and whether there is one.
fn plain(test: &Test) -> (&Test, bool) {
    match test {
        Test::Not(inner) => {
            let (inner, is_not) = plain(inner);
            (inner, !is_not)
        }
        test => (test, false),
    }
}

fn plain_mut(test: &mut Test) -> &mut Test {
    match test {
        Test::Not(inner) => plain_mut(inner),
        test => test,
    }
}

impl At {
    fn inside(mut self, i: usize) -> Option<Self> {
        *self.path.get_mut(self.depth)? = i;
        self.depth += 1;
        Some(self)
    }

    fn of(self, graph: &Graph) -> Option<&Test> {
        let mut all = &self.place.of(graph)?.ways.get(self.way)?.when;
        let mut found = None;
        for i in &self.path[..self.depth] {
            let test = all.get(*i)?;
            found = Some(test);
            if let (Test::Any(inner) | Test::All(inner), _) = plain(test) {
                all = inner;
            }
        }
        found
    }

    /// The list in which it is, and its place there.
    fn list(self, graph: &mut Graph) -> Option<(&mut Vec<Test>, usize)> {
        let mut all = &mut self.place.of_mut(graph)?.ways.get_mut(self.way)?.when;
        let (last, outer) = self.path[..self.depth].split_last()?;
        for i in outer {
            all = match plain_mut(all.get_mut(*i)?) {
                Test::Any(inner) | Test::All(inner) => inner,
                _ => return None,
            };
        }
        Some((all, *last))
    }

    fn change(self, graph: &mut Graph, change: impl FnOnce(&mut Test)) {
        if let Some((all, i)) = self.list(graph)
            && let Some(test) = all.get_mut(i)
        {
            change(test);
        }
    }
}

/// What the rows of some conditions look like. Names and numbers in them can change without new
/// rows.
pub fn outline(tests: &[Test]) -> String {
    tests
        .iter()
        .map(|test| match plain(test).0 {
            Test::Any(all) | Test::All(all) => format!("({})", outline(all)),
            Test::Above(..) | Test::Below(..) => "l".to_owned(),
            Test::On(_) | Test::Off(_) | Test::Fired(_) => "v".to_owned(),
            Test::For(_) => "t".to_owned(),
            Test::In(_) => "i".to_owned(),
            Test::During(_) => "d".to_owned(),
            Test::Not(_) => String::new(),
        })
        .collect()
}

fn subject(test: &Test) -> &str {
    match plain(test).0 {
        Test::Above(name, _)
        | Test::Below(name, _)
        | Test::On(name)
        | Test::Off(name)
        | Test::Fired(name) => name,
        Test::For(_) => SECONDS,
        Test::In(_) => INSIDE,
        Test::During(_) => DURING,
        Test::Any(_) | Test::All(_) | Test::Not(_) => SEVERAL,
    }
}

/// Which one of the words for a test is meant.
fn kind(test: &Test) -> usize {
    let (test, is_not) = plain(test);
    let not = usize::from(is_not);
    match test {
        Test::Above(..) => not * 5,
        Test::Below(..) => 1 + not * 5,
        Test::On(_) => 2 + not,
        Test::Off(_) => 3 - not,
        Test::Fired(_) => 4 + not * 3,
        Test::For(_) | Test::In(_) | Test::During(_) | Test::Not(_) => not,
        Test::Any(_) => not * 2,
        Test::All(_) => 1,
    }
}

fn words(test: &Test) -> &'static [&'static str] {
    match plain(test).0 {
        Test::For(_) => TIME,
        Test::In(_) => IS,
        Test::During(_) => GOES,
        Test::Any(_) | Test::All(_) | Test::Not(_) => GROUP,
        _ => VALUE,
    }
}

/// Asks in another way about the same.
fn turn_into(test: &mut Test, kind: usize) {
    let own = std::mem::replace(plain_mut(test), Test::For(0.0));
    let not = |test: Test, is_not: bool| {
        if is_not {
            Test::Not(Box::new(test))
        } else {
            test
        }
    };
    let limit = match own {
        Test::Above(_, limit) | Test::Below(_, limit) => limit,
        _ => 0.5,
    };
    *test = match own {
        Test::Above(name, _)
        | Test::Below(name, _)
        | Test::On(name)
        | Test::Off(name)
        | Test::Fired(name) => match kind {
            0 | 5 => not(Test::Above(name, limit), kind == 5),
            1 | 6 => not(Test::Below(name, limit), kind == 6),
            2 => Test::On(name),
            3 => Test::Off(name),
            _ => not(Test::Fired(name), kind == 7),
        },
        Test::Any(all) | Test::All(all) => match kind {
            1 => Test::All(all),
            _ => not(Test::Any(all), kind == 2),
        },
        own => not(own, kind == 1),
    };
}

/// What a way can ask about besides values.
#[derive(Clone, Default)]
pub struct Known {
    pub values: Vec<String>,
    /// The states inside of those where the way begins.
    pub inside: Vec<String>,
    /// The moments that go on for a while.
    pub windows: Vec<String>,
}

/// The rows for all conditions of a way.
pub fn rows(open: Open, place: Place, way: usize, known: &Known) -> Vec<Element> {
    let when = open
        .graph
        .with(|g| Some(place.of(g)?.ways.get(way)?.when.clone()));
    let mut all = Vec::new();
    let top = At {
        place,
        way,
        path: [0; DEEP],
        depth: 0,
    };
    add_rows(open, top, &when.unwrap_or_default(), known, &mut all);
    all
}

fn add_rows(open: Open, outer: At, tests: &[Test], known: &Known, all: &mut Vec<Element>) {
    for (i, test) in tests.iter().enumerate() {
        let Some(at) = outer.inside(i) else { continue };
        all.push(test_row(open, at, test, known));
        if let (Test::Any(inner) | Test::All(inner), _) = plain(test) {
            add_rows(open, at, inner, known, all);
        }
    }
}

fn test_row(open: Open, at: At, test: &Test, known: &Known) -> Element {
    let mut subjects = known.values.clone();
    subjects.push(SECONDS.into());
    if !known.inside.is_empty() {
        subjects.push(INSIDE.into());
    }
    if !known.windows.is_empty() {
        subjects.push(DURING.into());
    }
    if at.depth < DEEP {
        subjects.push(SEVERAL.into());
    }
    let first = |all: &[String]| all.first().cloned().unwrap_or_default();
    let (inside, window, value) = (
        first(&known.inside),
        first(&known.windows),
        first(&known.values),
    );
    let about = one_of(
        open,
        "The value that is asked",
        subjects,
        move |g| at.of(g).map(|t| subject(t).to_owned()),
        move |g, name| {
            at.change(g, |test| {
                let was_value = words(test) == VALUE;
                match name.as_str() {
                    SECONDS => *test = Test::For(0.5),
                    INSIDE => *test = Test::In(inside.clone()),
                    DURING => *test = Test::During(window.clone()),
                    SEVERAL => {
                        let own = std::mem::replace(test, Test::For(0.5));
                        let other = Test::On(value.clone());
                        *test = Test::Any(vec![own, other]);
                    }
                    name if was_value => {
                        if let Some(own) = crate::edit::value_of(plain_mut(test)) {
                            name.clone_into(own);
                        }
                    }
                    name => *test = Test::On(name.to_owned()),
                }
            });
        },
    );
    let kinds = words(test);
    let kind = bind(
        open,
        String::new(),
        move |g| at.of(g).map(kind),
        move |g, kind: usize| at.change(g, |test| turn_into(test, kind)),
    );
    let mut fields = Vec::new();
    if at.depth > 1 {
        let room = (at.depth - 1) as f32 * 16.0;
        fields.push((-room, Flex::row().with([])));
    }
    fields.extend(about.map(|f| (1.1, f)));
    fields.extend(kind.map(|k| (1.0, kit::choice("What is asked", kinds, k))));
    match plain(test).0 {
        Test::Above(..) | Test::Below(..) | Test::For(_) => {
            let limit = number(
                open,
                format!("Limit {:?} of way {}", &at.path[..at.depth], at.way + 1),
                FAR,
                move |g| match plain(at.of(g)?).0 {
                    Test::Above(_, limit) | Test::Below(_, limit) | Test::For(limit) => {
                        Some(*limit)
                    }
                    _ => None,
                },
                move |g, new| {
                    at.change(g, |test| {
                        if let Test::Above(_, limit) | Test::Below(_, limit) | Test::For(limit) =
                            plain_mut(test)
                        {
                            *limit = new;
                        }
                    });
                },
            );
            fields.extend(limit.map(|f| (-58.0, f)));
        }
        Test::In(_) | Test::During(_) => {
            let is_state = matches!(plain(test).0, Test::In(_));
            let names = if is_state {
                &known.inside
            } else {
                &known.windows
            };
            let name = one_of(
                open,
                if is_state {
                    "The state inside"
                } else {
                    "The moment that goes on"
                },
                names.clone(),
                move |g| match plain(at.of(g)?).0 {
                    Test::In(name) | Test::During(name) => Some(name.clone()),
                    _ => None,
                },
                move |g, new| {
                    at.change(g, |test| {
                        if let Test::In(name) | Test::During(name) = plain_mut(test) {
                            *name = new;
                        }
                    });
                },
            );
            fields.extend(name.map(|f| (1.0, f)));
        }
        Test::Any(_) | Test::All(_) => {
            let value = first(&known.values);
            let add = kit::button(icons::PLUS, "Add a condition to these", move |_| {
                open.edit("", |g| {
                    at.change(g, |test| {
                        if let Test::Any(all) | Test::All(all) = plain_mut(test) {
                            all.push(Test::On(value.clone()));
                        }
                    });
                });
            });
            fields.push((-26.0, add));
        }
        _ => {}
    }
    let remove = kit::button(icons::CROSS, "Remove the condition", move |_| {
        open.edit("", |g| {
            if let Some((all, i)) = at.list(g).filter(|(all, i)| *i < all.len()) {
                all.remove(i);
            }
        });
    });
    fields.push((-26.0, remove));
    row("", fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_way_to_ask_can_be_turned_into_every_other() {
        let tests = [
            Test::Above("a".into(), 2.0),
            Test::In("B".into()),
            Test::For(1.0),
            Test::During("c".into()),
            Test::Any(vec![Test::On("a".into())]),
        ];
        for test in tests {
            for wanted in 0..words(&test).len() {
                let mut test = test.clone();
                turn_into(&mut test, wanted);
                assert_eq!(kind(&test), wanted, "{test:?}");
                turn_into(&mut test, 0);
                assert_eq!(kind(&test), 0);
            }
        }
    }

    #[test]
    fn a_condition_is_found_inside_of_others() {
        let text = r#"{ "layers": [{ "states": [{ "name": "A" }], "ways": [{ "from": ["A"], "to": "A",
            "when": [{ "on": "x" }, { "not": { "any": [{ "for": 1 }, { "off": "y" }] } }] }] }] }"#;
        let mut graph = Graph::from_text(text).unwrap();
        let top = At {
            place: Place::layer(0),
            way: 0,
            path: [0; DEEP],
            depth: 0,
        };
        let at = top.inside(1).unwrap().inside(1).unwrap();
        assert_eq!(at.of(&graph), Some(&Test::Off("y".into())));
        at.change(&mut graph, |test| turn_into(test, 4));
        assert_eq!(at.of(&graph), Some(&Test::Fired("y".into())));
        assert_eq!(outline(&graph.layers[0].machine.ways[0].when), "v(tv)");
    }
}
