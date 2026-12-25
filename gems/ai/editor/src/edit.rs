//! Changes of a behaviour that keep it whole.

use std::collections::BTreeSet;

use ae_gem_ai::mind::{Abilities, Behaviour, Much, Set, State, Takes, Test, Way};

use crate::wires::{self, Arrow};

/// A name that is still free.
pub fn free_name(wish: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let base = wish
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end();
    let numbers = (2..).map(|i| format!("{base} {i}"));
    let mut all = [wish.to_owned()].into_iter().chain(numbers);
    all.find(|n| !is_taken(n)).unwrap_or_default()
}

/// Adds a state inside of another one, or outside of all, and says which one it is.
pub fn add_state(it: &mut Behaviour, new: State, outer: Option<usize>, at: [f32; 2]) -> usize {
    let name = free_name(&new.name, |n| wires::find(it, n).is_some());
    let inside = outer.and_then(|o| it.states.get(o));
    let inside = inside.map(|s| s.name.clone()).unwrap_or_default();
    it.states.push(State {
        name,
        inside,
        at: Some(at),
        ..new
    });
    it.states.len() - 1
}

/// Gives a state another name, everywhere. False if the name is taken, or none.
pub fn rename_state(it: &mut Behaviour, state: usize, name: &str) -> bool {
    if name.is_empty() || it.states.iter().any(|s| s.name == name) {
        return false;
    }
    let old = std::mem::replace(&mut it.states[state].name, name.to_owned());
    let inside = it.states.iter_mut().map(|s| &mut s.inside);
    let ways = it.ways.iter_mut();
    let ways = ways.flat_map(|w| w.from.iter_mut().chain([&mut w.to]));
    for known in inside.chain(ways).filter(|n| **n == old) {
        name.clone_into(known);
    }
    true
}

/// Some states with all that is inside of them.
pub fn with_inner(it: &Behaviour, which: &BTreeSet<usize>) -> BTreeSet<usize> {
    let is_in = |s: &usize| {
        which.contains(s)
            || wires::around(it, *s)
                .iter()
                .any(|outer| which.contains(outer))
    };
    (0..it.states.len()).filter(is_in).collect()
}

/// Removes states with all that is inside of them, and the ways from and to them.
pub fn remove_states(it: &mut Behaviour, which: &BTreeSet<usize>) {
    let gone = with_inner(it, which);
    let names: BTreeSet<String> = gone.iter().map(|s| it.states[*s].name.clone()).collect();
    it.states.retain(|s| !names.contains(&s.name));
    it.ways.retain_mut(|way| {
        let was_everywhere = way.from.is_empty();
        way.from.retain(|n| !names.contains(n));
        !names.contains(&way.to) && (was_everywhere || !way.from.is_empty())
    });
}

/// Some states with what is inside of them and the ways between them, to copy them.
pub fn copied(it: &Behaviour, which: &BTreeSet<usize>) -> Behaviour {
    let all = with_inner(it, which);
    let mut states: Vec<State> = all.iter().map(|s| it.states[*s].clone()).collect();
    let names: BTreeSet<String> = states.iter().map(|s| s.name.clone()).collect();
    for state in &mut states {
        if !names.contains(&state.inside) {
            state.inside.clear();
        }
    }
    let ways = it.ways.iter().filter(|w| names.contains(&w.to));
    let ways = ways.filter_map(|way| {
        let from = way.from.iter().filter(|f| names.contains(*f)).cloned();
        let from: Vec<String> = from.collect();
        (!from.is_empty()).then(|| Way {
            from,
            ..way.clone()
        })
    });
    Behaviour {
        ways: ways.collect(),
        states,
        ..Behaviour::default()
    }
}

/// Adds copied states under free names inside of a state, and says which ones are the outer ones.
pub fn paste(
    it: &mut Behaviour,
    what: &Behaviour,
    outer: Option<usize>,
    by: [f32; 2],
) -> Vec<usize> {
    let outer = outer.and_then(|o| it.states.get(o)).map(|s| s.name.clone());
    let first = it.states.len();
    let mut names: Vec<(String, String)> = Vec::new();
    for state in &what.states {
        let name = free_name(&state.name, |n| wires::find(it, n).is_some());
        names.push((state.name.clone(), name.clone()));
        it.states.push(State {
            name,
            ..state.clone()
        });
    }
    let new = |old: &str| names.iter().find(|(o, _)| o == old).map(|(_, n)| n.clone());
    let mut outermost = Vec::new();
    for (i, state) in it.states.iter_mut().enumerate().skip(first) {
        if let Some(inside) = new(&state.inside) {
            state.inside = inside;
        } else {
            state.inside = outer.clone().unwrap_or_default();
            state.at = state.at.map(|[x, y]| [x + by[0], y + by[1]]);
            outermost.push(i);
        }
    }
    it.ways.extend(what.ways.iter().filter_map(|way| {
        Some(Way {
            from: way.from.iter().filter_map(|f| new(f)).collect(),
            to: new(&way.to)?,
            ..way.clone()
        })
    }));
    outermost
}

/// Makes a state the first one of those beside it.
pub fn begin_with(it: &mut Behaviour, state: usize) -> usize {
    let beside = wires::inside(it, wires::around(it, state).first().copied());
    let to = beside.first().copied().unwrap_or(state);
    let state = it.states.remove(state);
    it.states.insert(to, state);
    to
}

/// Puts a state inside of another one, or out of all, and leaves it where it is seen. False if it
/// would be inside of itself, or too deep.
pub fn move_into(it: &mut Behaviour, state: usize, outer: Option<usize>) -> bool {
    let new = outer.map(|o| wires::around(it, o));
    if outer == Some(state) || new.as_ref().is_some_and(|all| all.contains(&state)) {
        return false;
    }
    let depth = |s: usize| wires::around(it, s).len();
    let own = with_inner(it, &[state].into());
    let deepest = own.iter().map(|s| depth(*s)).max().unwrap_or(0) - depth(state);
    if new.map_or(0, |all| all.len() + 1) + deepest >= ae_gem_ai::mind::DEEPEST {
        return false;
    }
    wires::settle(it);
    let at = wires::place(it, state);
    let base = outer.map_or(ae_editor::astra::Point::ZERO, |o| wires::place(it, o));
    let inside = outer.map(|o| it.states[o].name.clone()).unwrap_or_default();
    it.states[state].inside = inside;
    it.states[state].at = Some([at.x - base.x, at.y - base.y]);
    true
}

/// Adds a way from a state, or from everywhere, to another one.
pub fn connect(it: &mut Behaviour, arrow: Arrow) {
    let name = |state: usize| it.states.get(state).map(|s| s.name.clone());
    let from = match arrow.from.map(name) {
        None => Vec::new(),
        Some(Some(from)) => vec![from],
        Some(None) => return,
    };
    let Some(to) = name(arrow.to) else { return };
    // From everywhere without a condition it would be gone at once, again and again.
    let when = if from.is_empty() {
        vec![Test::Fired("go".into())]
    } else {
        Vec::new()
    };
    wires::settle(it);
    it.ways.push(Way {
        from,
        to,
        when,
        ..Way::default()
    });
}

/// The ways that begin in a state, or in every one. With `to` only those that lead there.
pub fn ways_of(it: &Behaviour, state: Option<usize>, to: Option<usize>) -> Vec<usize> {
    let name = |s: Option<usize>| s.and_then(|s| it.states.get(s)).map(|s| &s.name);
    let (own, to) = (name(state), name(to));
    let is_own = |way: &Way| match own {
        Some(own) => way.from.contains(own),
        None => way.from.is_empty(),
    };
    let ways = it.ways.iter().enumerate();
    ways.filter(|(_, w)| is_own(w) && to.is_none_or(|to| *to == w.to))
        .map(|(i, _)| i)
        .collect()
}

/// Removes a way from one of its states, or all of it if there is no other.
pub fn cut(it: &mut Behaviour, way: usize, from: Option<usize>) {
    let name = from.and_then(|s| it.states.get(s)).map(|s| s.name.clone());
    let Some(own) = it.ways.get_mut(way) else {
        return;
    };
    if let Some(name) = name {
        own.from.retain(|f| *f != name);
        if !own.from.is_empty() {
            return;
        }
    }
    it.ways.remove(way);
}

/// Removes all ways of an arrow.
pub fn cut_all(it: &mut Behaviour, arrow: Arrow) {
    for way in ways_of(it, arrow.from, Some(arrow.to)).into_iter().rev() {
        cut(it, way, arrow.from);
    }
}

/// Calls something with every place where the name of a value can be.
fn names(it: &mut Behaviour, can: &Abilities, mut each: impl FnMut(&mut String)) {
    fn much(much: &mut Much, each: &mut dyn FnMut(&mut String)) {
        if let Much::Value(name) = much {
            each(name);
        }
    }
    fn tests(all: &mut [Test], each: &mut dyn FnMut(&mut String)) {
        for test in all {
            match test {
                Test::Above(name, than) | Test::Below(name, than) => {
                    each(name);
                    much(than, each);
                }
                Test::On(name) | Test::Off(name) => each(name),
                Test::Fired(_) => {}
                Test::Any(all) | Test::All(all) | Test::None(all) => tests(all, each),
            }
        }
    }
    for state in &mut it.states {
        for score in &mut state.score {
            much(&mut score.of, &mut each);
        }
        for task in &mut state.does {
            let settings = can.task(&task.what).map_or(&[][..], |kind| kind.settings);
            for setting in settings {
                let is_name = matches!(
                    setting.takes,
                    Takes::Number { .. } | Takes::Target(_) | Takes::Value
                );
                if let Some(Set::Text(name)) = task.set.get_mut(setting.key).filter(|_| is_name) {
                    each(name);
                }
            }
        }
    }
    for way in &mut it.ways {
        tests(&mut way.when, &mut each);
    }
}

/// Whether anything asks for a value.
pub fn is_used(it: &Behaviour, can: &Abilities, value: &str) -> bool {
    let mut is_used = false;
    names(&mut it.clone(), can, |name| is_used |= name == value);
    is_used
}

/// Gives a value another name, everywhere. False if the name is taken, or none.
pub fn rename_value(it: &mut Behaviour, can: &Abilities, value: usize, new: &str) -> bool {
    if new.is_empty() || it.values.iter().any(|v| v.name == new) {
        return false;
    }
    let old = std::mem::replace(&mut it.values[value].name, new.to_owned());
    names(it, can, |name| {
        if *name == old {
            new.clone_into(name);
        }
    });
    true
}

/// The kinds of conditions, as the panel names them.
pub const TESTS: &[&str] = &[
    "is so",
    "is not so",
    "is above",
    "is below",
    "happens",
    "One of these",
    "All of these",
    "None of these",
];

/// Which of [`TESTS`] a condition is.
pub fn kind(test: &Test) -> usize {
    match test {
        Test::On(_) => 0,
        Test::Off(_) => 1,
        Test::Above(..) => 2,
        Test::Below(..) => 3,
        Test::Fired(_) => 4,
        Test::Any(_) => 5,
        Test::All(_) => 6,
        Test::None(_) => 7,
    }
}

/// The conditions inside of a condition.
pub fn inner(test: &mut Test) -> Option<&mut Vec<Test>> {
    match test {
        Test::Any(all) | Test::All(all) | Test::None(all) => Some(all),
        _ => None,
    }
}

/// Another kind of condition, which keeps as much as it can.
pub fn turn_into(test: &Test, kind: usize) -> Test {
    let (name, than) = match test {
        Test::Above(name, than) | Test::Below(name, than) => (name.clone(), than.clone()),
        Test::On(name) | Test::Off(name) => (name.clone(), Much::Fixed(0.5)),
        _ => ("seconds".into(), Much::Fixed(1.0)),
    };
    let all = match test {
        Test::Any(all) | Test::All(all) | Test::None(all) => all.clone(),
        other => vec![other.clone()],
    };
    match kind {
        0 => Test::On(name),
        1 => Test::Off(name),
        2 => Test::Above(name, than),
        3 => Test::Below(name, than),
        4 => Test::Fired("go".into()),
        5 => Test::Any(all),
        6 => Test::All(all),
        _ => Test::None(all),
    }
}

/// A condition, by its number in the list and in those inside of it.
pub fn test_at<'a>(way: &'a Way, path: &[usize]) -> Option<&'a Test> {
    let (first, rest) = path.split_first()?;
    let mut at = way.when.get(*first)?;
    for i in rest {
        at = match at {
            Test::Any(all) | Test::All(all) | Test::None(all) => all.get(*i)?,
            _ => return None,
        };
    }
    Some(at)
}

/// The list in which a condition is.
pub fn list_of<'a>(way: &'a mut Way, path: &[usize]) -> Option<&'a mut Vec<Test>> {
    let outer = path.get(..path.len().checked_sub(1)?)?;
    let mut list = &mut way.when;
    for i in outer {
        list = inner(list.get_mut(*i)?)?;
    }
    Some(list)
}

/// The same, to change it.
pub fn test_mut<'a>(way: &'a mut Way, path: &[usize]) -> Option<&'a mut Test> {
    list_of(way, path)?.get_mut(*path.last()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae_gem_ai::mind::{AddMind, Setting, TaskKind};

    fn guard() -> Behaviour {
        let text = r#"{ "values": [{ "name": "life" }], "states": [
            { "name": "Calm", "does": [{ "do": "wait", "seconds": "life" }], "score": [{ "of": "life" }] },
            { "name": "Fight" }, { "name": "Hunt", "inside": "Fight" }, { "name": "Strike", "inside": "Fight" }
        ], "ways": [
            { "from": ["Calm", "Hunt"], "to": "Strike", "when": [{ "any": [{ "above": ["seconds", "life"] }] }] },
            { "to": "Fight", "when": [{ "on": "life" }] }
        ] }"#;
        Behaviour::from_text(text).unwrap()
    }

    #[test]
    fn a_box_goes_with_all_that_is_in_it() {
        let mut it = guard();
        remove_states(&mut it, &[1].into());
        assert_eq!((it.states.len(), it.ways.len()), (1, 0));
        let mut it = guard();
        remove_states(&mut it, &[0].into());
        assert_eq!(it.ways[0].from, ["Hunt"]);
    }

    #[test]
    fn copies_have_names_of_their_own() {
        let mut it = guard();
        let what = copied(&it, &[1].into());
        assert_eq!((what.states.len(), what.ways.len()), (3, 1));
        assert_eq!(paste(&mut it, &what, None, [0.0; 2]), [4]);
        let names: Vec<_> = it.states.iter().map(|s| &*s.name).collect();
        assert_eq!(names[4..], ["Fight 2", "Hunt 2", "Strike 2"]);
        assert_eq!(it.states[5].inside, "Fight 2");
        let last = it.ways.last().unwrap();
        assert_eq!((&*last.from[0], &*last.to), ("Hunt 2", "Strike 2"));
    }

    #[test]
    fn another_name_is_written_everywhere() {
        let mut it = guard();
        assert!(!rename_state(&mut it, 1, "Calm") && !rename_state(&mut it, 1, ""));
        assert!(rename_state(&mut it, 1, "War"));
        assert_eq!((&*it.states[2].inside, &*it.ways[1].to), ("War", "War"));
        let mut app = astra_engine_client::prelude::App::new();
        const SECONDS: &[Setting] = &[Setting::number("seconds", "", "", 1.0, (0.0, 9.0), "s")];
        app.add_task(TaskKind::new("wait", "", SECONDS, |_, _| {
            ae_gem_ai::Does::Done
        }));
        let can = app.world().resource::<Abilities>().clone();
        assert!(is_used(&it, &can, "life") && !is_used(&it, &can, "seconds 2"));
        assert!(rename_value(&mut it, &can, 0, "health"));
        assert!(!is_used(&it, &can, "life"));
        assert_eq!(
            it.states[0].does[0].set["seconds"],
            Set::Text("health".into())
        );
        assert_eq!(it.states[0].score[0].of, Much::Value("health".into()));
    }

    #[test]
    fn states_go_into_others_but_not_into_themselves() {
        let mut it = guard();
        assert!(!move_into(&mut it, 1, Some(2)) && !move_into(&mut it, 1, Some(1)));
        wires::settle(&mut it);
        let before = wires::place(&it, 0);
        assert!(move_into(&mut it, 0, Some(1)));
        assert_eq!(it.states[0].inside, "Fight");
        assert_eq!(wires::place(&it, 0), before);
        assert_eq!(begin_with(&mut it, 3), 0);
        assert_eq!(it.states[0].name, "Strike");
    }

    #[test]
    fn conditions_are_found_inside_of_others() {
        let mut it = guard();
        let way = &mut it.ways[0];
        assert_eq!(kind(test_at(way, &[0, 0]).unwrap()), 2);
        list_of(way, &[0, 0]).unwrap().push(Test::On("x".into()));
        *test_mut(way, &[0, 1]).unwrap() = Test::Off("x".into());
        assert_eq!(kind(test_at(way, &[0, 1]).unwrap()), 1);
        assert!(test_at(way, &[0, 0, 0]).is_none() && test_at(way, &[]).is_none());
    }
}
