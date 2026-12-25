//! Changes to the states of a graph that keep it whole: names that are used elsewhere change there
//! too, and a way without a beginning never turns into one from everywhere.

use std::collections::BTreeSet;

use ae_gem_animation::{Does, Graph, Machine, Much, State, Test, Way};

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

fn is_state(machine: &Machine, name: &str) -> bool {
    machine.states.iter().any(|s| s.name == name)
}

/// Adds a state and says which one it is.
pub fn add_state(machine: &mut Machine, wish: &str, does: Does, at: [f32; 2]) -> usize {
    machine.states.push(State {
        name: free_name(wish, |n| is_state(machine, n)),
        does,
        at: Some(at),
        ..State::default()
    });
    machine.states.len() - 1
}

/// Renames a state, also in the ways. False if the name cannot be used.
pub fn rename_state(machine: &mut Machine, state: usize, name: &str) -> bool {
    if name.trim().is_empty() || is_state(machine, name) {
        return false;
    }
    let Some(state) = machine.states.get_mut(state) else {
        return false;
    };
    let old = std::mem::replace(&mut state.name, name.to_owned());
    for way in &mut machine.ways {
        let from = way.from.iter_mut();
        for used in from.chain([&mut way.to]).filter(|n| **n == old) {
            name.clone_into(used);
        }
    }
    true
}

/// Takes states away, with the ways that need them. One is always left.
pub fn remove_states(machine: &mut Machine, gone: &BTreeSet<usize>) {
    let count = machine.states.len();
    let gone: BTreeSet<usize> = gone.iter().copied().filter(|i| *i < count).collect();
    if gone.len() >= count {
        return;
    }
    let names: BTreeSet<String> = gone
        .iter()
        .map(|i| machine.states[*i].name.clone())
        .collect();
    let mut i = 0;
    machine.states.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
    machine.ways.retain_mut(|way| {
        let was_everywhere = way.from.is_empty();
        way.from.retain(|n| !names.contains(n));
        !names.contains(&way.to) && (was_everywhere || !way.from.is_empty())
    });
}

/// Some states with the ways between them, to copy them.
pub fn copied(machine: &Machine, which: &BTreeSet<usize>) -> Machine {
    let states = which.iter().filter_map(|i| machine.states.get(*i).cloned());
    let states: Vec<State> = states.collect();
    let is_in = |name: &String| states.iter().any(|s| s.name == *name);
    let ways = machine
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
    Machine {
        states,
        ways,
        at: None,
    }
}

/// Adds copied states under free names, and says which ones they are.
pub fn paste(machine: &mut Machine, what: &Machine, by: [f32; 2]) -> Vec<usize> {
    let first = machine.states.len();
    let mut names: Vec<(String, String)> = Vec::new();
    for state in &what.states {
        let name = free_name(&state.name, |n| is_state(machine, n));
        names.push((state.name.clone(), name.clone()));
        machine.states.push(State {
            name,
            at: state.at.map(|[x, y]| [x + by[0], y + by[1]]),
            ..state.clone()
        });
    }
    let new = |old: &String| names.iter().find(|(o, _)| o == old).map(|(_, n)| n.clone());
    machine.ways.extend(what.ways.iter().filter_map(|way| {
        Some(Way {
            from: way.from.iter().filter_map(new).collect(),
            to: new(&way.to)?,
            ..way.clone()
        })
    }));
    (first..machine.states.len()).collect()
}

/// Takes away the ways from one state, or from everywhere, to another one.
pub fn part(machine: &mut Machine, from: Option<usize>, to: usize) {
    let name = |state: usize| machine.states.get(state).map(|s| s.name.clone());
    let (begin, Some(to)) = (from.and_then(name), name(to)) else {
        return;
    };
    machine.ways.retain_mut(|way| {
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
pub fn cut(machine: &mut Machine, way: usize, from: Option<usize>) {
    let Some(it) = machine.ways.get_mut(way) else {
        return;
    };
    if let Some(from) = from.filter(|f| *f < it.from.len()) {
        it.from.remove(from);
        if !it.from.is_empty() {
            return;
        }
    }
    machine.ways.remove(way);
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
    for layer in &mut graph.layers {
        in_much(&mut layer.much, &mut each);
        for_machine(&mut layer.machine, &mut each);
    }
    for curve in &mut graph.curves {
        each(&mut curve.value);
    }
}

fn in_much(much: &mut Much, each: &mut dyn FnMut(&mut String)) {
    if let Much::Value(name) = much {
        each(name);
    }
}

fn for_machine(machine: &mut Machine, each: &mut dyn FnMut(&mut String)) {
    for state in &mut machine.states {
        in_much(&mut state.speed, each);
        match &mut state.does {
            Does::Line { by, .. } => each(by),
            Does::Plane { by, .. } => by.iter_mut().for_each(&mut *each),
            Does::Inside(inner) => for_machine(inner, each),
            Does::Nothing | Does::Motion(_) | Does::Choose { .. } | Does::Junction => {}
        }
    }
    for test in machine.ways.iter_mut().flat_map(|w| &mut w.when) {
        for_test(test, &mut |test| {
            if let Some(name) = value_of(test) {
                each(name);
            }
        });
    }
}

/// Every test, also those inside of others.
fn for_test(test: &mut Test, each: &mut dyn FnMut(&mut Test)) {
    each(test);
    match test {
        Test::Any(all) | Test::All(all) => all.iter_mut().for_each(|t| for_test(t, each)),
        Test::Not(inner) => for_test(inner, each),
        _ => {}
    }
}

/// The value that a test asks for, if it asks for one.
pub fn value_of(test: &mut Test) -> Option<&mut String> {
    match test {
        Test::Above(name, _)
        | Test::Below(name, _)
        | Test::On(name)
        | Test::Off(name)
        | Test::Fired(name) => Some(name),
        _ => None,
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
    fn look(machine: &Machine, name: &str, found: &mut Option<Use>) {
        for test in machine.ways.iter().flat_map(|w| &w.when) {
            for_test(&mut test.clone(), &mut |test| {
                let is = value_of(test).is_some_and(|own| own == name);
                let of = match test {
                    Test::Fired(_) => Use::Fired,
                    Test::On(_) | Test::Off(_) => Use::Switch,
                    _ => Use::Number,
                };
                if is && found.is_none() {
                    *found = Some(of);
                }
            });
        }
        for state in &machine.states {
            if let Does::Inside(inner) = &state.does {
                look(inner, name, found);
            }
        }
    }
    let mut found = None;
    for layer in &graph.layers {
        look(&layer.machine, name, &mut found);
    }
    found.unwrap_or(Use::Number)
}

/// The movements that a state shows.
pub fn motions_of(does: &Does) -> Vec<&str> {
    match does {
        Does::Nothing | Does::Inside(_) | Does::Junction => Vec::new(),
        Does::Motion(name) => vec![name],
        Does::Line { motions, .. } => motions.iter().map(|m| m.1.as_str()).collect(),
        Does::Plane { motions, .. } => motions.iter().map(|m| m.1.as_str()).collect(),
        Does::Choose { motions } => motions.iter().map(String::as_str).collect(),
    }
}

/// Puts some states inside of a new one, which gets the ways that led to them and away from them.
/// Says which one it is.
///
/// # Errors
///
/// Why it cannot be done.
pub fn nest(machine: &mut Machine, which: &BTreeSet<usize>) -> Result<usize, &'static str> {
    let is_in = |state: usize| which.contains(&state);
    let names: BTreeSet<String> = which
        .iter()
        .filter_map(|i| machine.states.get(*i).map(|s| s.name.clone()))
        .collect();
    if names.is_empty() {
        return Err("Select the states first");
    }
    let has = |name: &String| names.contains(name);
    // Where it is entered from outside. It can only begin with one of them.
    let mut entries: Vec<&String> = Vec::new();
    let from_outside = |way: &&Way| way.from.is_empty() || way.from.iter().any(|f| !has(f));
    let outer = machine.ways.iter().filter(|w| has(&w.to));
    for way in outer.filter(from_outside) {
        if !entries.contains(&&way.to) {
            entries.push(&way.to);
        }
    }
    if which.contains(&0) && !entries.contains(&&machine.states[0].name) {
        entries.push(&machine.states[0].name);
    }
    if entries.len() > 1 {
        return Err("Ways from outside lead to more than one of these states");
    }
    let first = entries.first().map(|name| (*name).clone());
    let name = free_name("Group", |n| is_state(machine, n));
    let mut inner = copied(machine, which);
    if let Some(first) = &first
        && let Some(at) = inner.states.iter().position(|s| s.name == *first)
    {
        let first = inner.states.remove(at);
        inner.states.insert(0, first);
    }
    let at = which.iter().find_map(|i| machine.states.get(*i)?.at);
    let mut ways = Vec::new();
    for mut way in std::mem::take(&mut machine.ways) {
        let (inside, outside): (Vec<String>, Vec<String>) =
            std::mem::take(&mut way.from).into_iter().partition(has);
        let is_every = inside.is_empty() && outside.is_empty();
        let leads_in = has(&way.to);
        if leads_in {
            name.clone_into(&mut way.to);
        }
        if is_every || !outside.is_empty() {
            ways.push(Way {
                from: outside,
                ..way.clone()
            });
        }
        if !leads_in && !inside.is_empty() {
            // It still begins only in those in which it began.
            let mut inside: Vec<Test> = inside.into_iter().map(Test::In).collect();
            if inside.len() < names.len() {
                let only = if inside.len() == 1 {
                    inside.remove(0)
                } else {
                    Test::Any(inside)
                };
                way.when.push(only);
            }
            way.from = vec![name.clone()];
            ways.push(way);
        }
    }
    machine.ways = ways;
    let place = which.first().copied().unwrap_or(0);
    let mut i = 0;
    machine.states.retain(|_| {
        i += 1;
        !is_in(i - 1)
    });
    let place = place.min(machine.states.len());
    let state = State {
        name,
        does: Does::Inside(inner),
        at,
        ..State::default()
    };
    machine.states.insert(place, state);
    Ok(place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae_gem_animation::Layer;

    fn layer() -> Machine {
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
        Machine {
            states: ["A", "B", "C"].map(state).into(),
            ways: vec![way(&["A", "B"], "C"), way(&["C"], "A"), way(&[], "B")],
            at: None,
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
            layers: vec![Layer {
                machine: it,
                ..Layer::default()
            }],
            ..Graph::default()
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

    #[test]
    fn states_are_put_inside_of_a_new_one() {
        let text = r#"{ "layers": [{ "states": [{ "name": "Go" }, { "name": "Land" }, { "name": "Fly" }],
            "ways": [{ "from": ["Go"], "to": "Fly" }, { "from": ["Fly"], "to": "Land" },
                { "from": ["Land"], "to": "Go" }, { "to": "Go" }] }] }"#;
        let mut it = Graph::from_text(text).unwrap().layers.remove(0).machine;
        assert!(nest(&mut it.clone(), &[0, 1, 2].into()).is_ok());
        assert_eq!(nest(&mut it, &[1, 2].into()), Ok(1));
        assert_eq!(it.states.len(), 2);
        let Does::Inside(inner) = &it.states[1].does else {
            panic!("it has states inside")
        };
        assert_eq!((&*inner.states[0].name, inner.ways.len()), ("Fly", 1));
        assert_eq!((&*it.ways[0].from[0], &*it.ways[0].to), ("Go", "Group"));
        assert_eq!(it.ways[1].from, ["Group"]);
        assert_eq!(it.ways[1].when, [Test::In("Land".into())]);
        assert!(it.ways[2].from.is_empty() && it.ways.len() == 3);
        // Both are entered from outside.
        assert!(nest(&mut layer(), &[1, 2].into()).is_err());
    }
}
