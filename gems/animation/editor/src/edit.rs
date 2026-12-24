//! Changes to a layer of a graph that keep it whole: names that are used elsewhere change there
//! too, and a way without a beginning never turns into one from everywhere.

use std::collections::BTreeSet;

use ae_gem_animation::{Does, Graph, Layer, Much, State, Test, Way};

/// A name that is still free: `Walk`, `Walk 2`, `Walk 3`.
pub fn free_name(wish: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let wish = if wish.trim().is_empty() { "New" } else { wish };
    if !is_taken(wish) {
        return wish.to_owned();
    }
    let mut number = 2;
    loop {
        let name = format!("{wish} {number}");
        if !is_taken(&name) {
            return name;
        }
        number += 1;
    }
}

fn is_state(layer: &Layer, name: &str) -> bool {
    layer.states.iter().any(|s| s.name == name)
}

/// Adds a state and says which one it is.
pub fn add_state(layer: &mut Layer, wish: &str, does: Does, at: [f32; 2]) -> usize {
    layer.states.push(State {
        name: free_name(wish, |n| is_state(layer, n)),
        does,
        at: Some(at),
        ..State::default()
    });
    layer.states.len() - 1
}

/// Renames a state, also in the ways. False if the name cannot be used.
pub fn rename_state(layer: &mut Layer, state: usize, name: &str) -> bool {
    if name.trim().is_empty() || is_state(layer, name) {
        return false;
    }
    let Some(state) = layer.states.get_mut(state) else {
        return false;
    };
    let old = std::mem::replace(&mut state.name, name.to_owned());
    for way in &mut layer.ways {
        let from = way.from.iter_mut();
        for used in from.chain([&mut way.to]).filter(|n| **n == old) {
            name.clone_into(used);
        }
    }
    true
}

/// Takes states away, with the ways that need them. One is always left.
pub fn remove_states(layer: &mut Layer, gone: &BTreeSet<usize>) {
    let count = layer.states.len();
    let gone: BTreeSet<usize> = gone.iter().copied().filter(|i| *i < count).collect();
    if gone.len() >= count {
        return;
    }
    let names: BTreeSet<String> = gone.iter().map(|i| layer.states[*i].name.clone()).collect();
    let mut i = 0;
    layer.states.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
    layer.ways.retain_mut(|way| {
        let was_everywhere = way.from.is_empty();
        way.from.retain(|n| !names.contains(n));
        !names.contains(&way.to) && (was_everywhere || !way.from.is_empty())
    });
}

/// Some states with the ways between them, to copy them.
pub fn copied(layer: &Layer, which: &BTreeSet<usize>) -> Layer {
    let states = which.iter().filter_map(|i| layer.states.get(*i).cloned());
    let states: Vec<State> = states.collect();
    let is_in = |name: &String| states.iter().any(|s| s.name == *name);
    let ways = layer
        .ways
        .iter()
        .filter(|w| is_in(&w.to))
        .filter_map(|way| {
            let from: Vec<String> = way.from.iter().filter(|f| is_in(f)).cloned().collect();
            (!from.is_empty()).then(|| Way {
                from,
                ..way.clone()
            })
        });
    let ways = ways.collect();
    Layer {
        states,
        ways,
        ..Layer::default()
    }
}

/// Adds copied states under free names, and says which ones they are.
pub fn paste(layer: &mut Layer, what: &Layer, by: [f32; 2]) -> Vec<usize> {
    let first = layer.states.len();
    let mut names: Vec<(String, String)> = Vec::new();
    for state in &what.states {
        let name = free_name(&state.name, |n| is_state(layer, n));
        names.push((state.name.clone(), name.clone()));
        layer.states.push(State {
            name,
            at: state.at.map(|[x, y]| [x + by[0], y + by[1]]),
            ..state.clone()
        });
    }
    let new = |old: &String| names.iter().find(|(o, _)| o == old).map(|(_, n)| n.clone());
    layer.ways.extend(what.ways.iter().filter_map(|way| {
        Some(Way {
            from: way.from.iter().filter_map(new).collect(),
            to: new(&way.to)?,
            ..way.clone()
        })
    }));
    (first..layer.states.len()).collect()
}

/// Takes away the ways from one state, or from everywhere, to another one.
pub fn part(layer: &mut Layer, from: Option<usize>, to: usize) {
    let name = |state: usize| layer.states.get(state).map(|s| s.name.clone());
    let (begin, Some(to)) = (from.and_then(name), name(to)) else {
        return;
    };
    layer.ways.retain_mut(|way| {
        if way.to != to {
            return true;
        }
        let was_everywhere = way.from.is_empty();
        match &begin {
            Some(begin) => way.from.retain(|f| f != begin),
            None => return !was_everywhere,
        }
        was_everywhere || !way.from.is_empty()
    });
}

/// Takes a beginning away from a way, and the way with the last one.
pub fn cut(layer: &mut Layer, way: usize, from: Option<usize>) {
    let Some(it) = layer.ways.get_mut(way) else {
        return;
    };
    if let Some(from) = from.filter(|f| *f < it.from.len()) {
        it.from.remove(from);
        if !it.from.is_empty() {
            return;
        }
    }
    layer.ways.remove(way);
}

/// Changes the name of a value everywhere. False if the name cannot be used.
pub fn rename_value(graph: &mut Graph, value: usize, name: &str) -> bool {
    let is_auto = ae_gem_animation::Auto::ALL.iter().any(|a| a.name() == name);
    let is_there = graph.values.iter().any(|v| v.name == name);
    if name.trim().is_empty() || is_auto || is_there {
        return false;
    }
    let Some(value) = graph.values.get_mut(value) else {
        return false;
    };
    let old = std::mem::replace(&mut value.name, name.to_owned());
    for_values(graph, |used| {
        if *used == old {
            name.clone_into(used);
        }
    });
    true
}

/// Whether anything asks for a value.
pub fn is_used(graph: &Graph, name: &str) -> bool {
    let mut is = false;
    for_values(&mut graph.clone(), |used| is |= used == name);
    is
}

fn for_values(graph: &mut Graph, mut each: impl FnMut(&mut String)) {
    let much = |much: &mut Much, each: &mut dyn FnMut(&mut String)| {
        if let Much::Value(name) = much {
            each(name);
        }
    };
    for layer in &mut graph.layers {
        much(&mut layer.much, &mut each);
        for state in &mut layer.states {
            much(&mut state.speed, &mut each);
            match &mut state.does {
                Does::Line { by, .. } => each(by),
                Does::Plane { by, .. } => by.iter_mut().for_each(&mut each),
                Does::Nothing | Does::Motion(_) | Does::Choose { .. } => {}
            }
        }
        for test in layer.ways.iter_mut().flat_map(|w| &mut w.when) {
            each(value_of(test));
        }
    }
}

/// The value that a test asks for.
pub fn value_of(test: &mut Test) -> &mut String {
    match test {
        Test::Above(name, _)
        | Test::Below(name, _)
        | Test::On(name)
        | Test::Off(name)
        | Test::Fired(name) => name,
    }
}

/// What a test can ask, in the order of [`kind`].
pub const TESTS: &[&str] = &[
    "is more than",
    "is less than",
    "is on",
    "is off",
    "is fired",
];

/// The place of a test in [`TESTS`].
pub fn kind(test: &Test) -> usize {
    match test {
        Test::Above(..) => 0,
        Test::Below(..) => 1,
        Test::On(_) => 2,
        Test::Off(_) => 3,
        Test::Fired(_) => 4,
    }
}

/// The number that a test compares with.
pub fn limit(test: &Test) -> Option<f32> {
    match test {
        Test::Above(_, limit) | Test::Below(_, limit) => Some(*limit),
        _ => None,
    }
}

/// A test of a kind in [`TESTS`].
pub fn test(kind: usize, name: String, limit: f32) -> Test {
    match kind {
        0 => Test::Above(name, limit),
        1 => Test::Below(name, limit),
        2 => Test::On(name),
        3 => Test::Off(name),
        _ => Test::Fired(name),
    }
}

/// How a value is used, which decides what one can try it with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// It is a number.
    Number,
    /// It is on or off.
    Switch,
    /// It happens.
    Fired,
}

/// How a value is used in a graph.
pub fn use_of(graph: &Graph, name: &str) -> Use {
    let tests = graph.layers.iter().flat_map(|l| &l.ways);
    let mut tests = tests.flat_map(|w| &w.when).filter_map(|t| {
        let mut t = t.clone();
        (value_of(&mut t) == name).then(|| kind(&t))
    });
    match tests.next() {
        Some(4) => Use::Fired,
        Some(2 | 3) => Use::Switch,
        _ => Use::Number,
    }
}

/// The movements that a state shows.
pub fn motions_of(does: &Does) -> Vec<&str> {
    match does {
        Does::Nothing => Vec::new(),
        Does::Motion(name) => vec![name],
        Does::Line { motions, .. } => motions.iter().map(|m| m.1.as_str()).collect(),
        Does::Plane { motions, .. } => motions.iter().map(|m| m.1.as_str()).collect(),
        Does::Choose { motions } => motions.iter().map(String::as_str).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer() -> Layer {
        let state = |name: &str| State {
            name: name.into(),
            at: Some([0.0; 2]),
            ..State::default()
        };
        let way = |from: &[&str], to: &str| Way {
            from: from.iter().map(|f| (*f).into()).collect(),
            to: to.into(),
            when: vec![Test::On("go".into())],
            ..Way::default()
        };
        Layer {
            states: ["A", "B", "C"].map(state).into(),
            ways: vec![way(&["A", "B"], "C"), way(&["C"], "A"), way(&[], "B")],
            ..Layer::default()
        }
    }

    #[test]
    fn a_way_without_its_beginning_does_not_begin_everywhere() {
        let mut it = layer();
        remove_states(&mut it, &[2].into());
        assert_eq!(it.ways.len(), 1, "only the one from everywhere to B");
        let mut it = layer();
        remove_states(&mut it, &[0].into());
        assert_eq!(it.ways[0].from, ["B"]);
        cut(&mut it, 0, Some(0));
        assert!(it.ways.iter().all(|w| w.to != "C"));
        let all = (0..9).collect();
        remove_states(&mut it, &all);
        assert_eq!(it.states.len(), 2, "one has to be left");
    }

    #[test]
    fn names_change_everywhere() {
        let mut it = layer();
        assert!(!rename_state(&mut it, 0, "B") && !rename_state(&mut it, 0, " "));
        assert!(rename_state(&mut it, 0, "Start"));
        assert_eq!((&*it.ways[0].from[0], &*it.ways[1].to), ("Start", "Start"));
        let values = vec![ae_gem_animation::GraphValue {
            name: "go".into(),
            first: 0.0,
        }];
        let mut graph = Graph {
            values,
            layers: vec![it],
            events: Vec::new(),
        };
        assert_eq!(use_of(&graph, "go"), Use::Switch);
        assert!(!rename_value(&mut graph, 0, "speed"));
        assert!(rename_value(&mut graph, 0, "run"));
        assert!(is_used(&graph, "run") && !is_used(&graph, "go"));
    }

    #[test]
    fn copies_have_the_ways_between_them() {
        let mut it = layer();
        let what = copied(&it, &[0, 2].into());
        let new = paste(&mut it, &what, [40.0, 40.0]);
        assert_eq!(new, [3, 4]);
        assert_eq!(it.states[3].name, "A 2");
        assert_eq!(it.states[3].at, Some([40.0, 40.0]));
        assert_eq!((&*it.ways[3].from[0], &*it.ways[3].to), ("A 2", "C 2"));
        assert_eq!(it.ways.len(), 5);
    }

    #[test]
    fn an_arrow_is_all_ways_between_two_states() {
        let mut it = layer();
        part(&mut it, Some(0), 2);
        assert_eq!(it.ways[0].from, ["B"]);
        part(&mut it, Some(1), 2);
        assert_eq!(it.ways.len(), 2);
        part(&mut it, None, 1);
        assert_eq!(it.ways.len(), 1);
    }
}
