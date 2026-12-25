//! What is set about the state or the arrow that is selected, or about the behaviour if there is
//! none.

use ae_editor::astra::reactive::untrack;
use ae_editor::astra::ui::{Element, EventCx};
use ae_editor::astra::widgets::{Dropdown, Dynamic, Flex, MenuEntry, ScrollArea};
use ae_editor::kit::{self, head, icons, named, row, title};
use ae_gem_ai::mind::{
    Begins, Behaviour, Holds, Much, Own, Score, Set, Setting, State, Takes, Task, Test, Way, Whose,
};

use crate::ENDING;
use crate::canvas;
use crate::edit;
use crate::wires::{self, Arrow};
use crate::work::{Doc, Work};

const FAR: [f64; 2] = [-1e6, 1e6];
/// The width of a button beside a field, in pixels.
const BUTTON: f32 = -26.0;
const BEGINS: &[&str] = &["The first", "The best", "Any of them", "The last one"];
const BEGIN: [Begins; 4] = [Begins::First, Begins::Best, Begins::Random, Begins::Last];
const HOLDS: &[&str] = &["A number", "An object or a place"];
const WHOSE: &[&str] = &["Each has its own", "One for a squad", "One for the world"];
const WHO: [Whose; 3] = [Whose::Own, Whose::Squad, Whose::World];

type Rows = Vec<Element>;

/// What is chosen.
#[derive(Clone, Copy, PartialEq)]
enum What {
    None,
    Behaviour,
    State(usize),
    Several(usize),
    Every,
    Arrow(Arrow),
}

/// What the rows are made for. If only a number or a name changes, they stay.
#[derive(Clone, PartialEq)]
struct Shape {
    path: Option<String>,
    what: What,
    parts: Vec<String>,
}

fn is_name(set: Option<&Set>) -> bool {
    matches!(set, Some(Set::Text(_)))
}

fn way_shape(way: &Way) -> String {
    fn tests(all: &[Test]) -> String {
        let parts = all.iter().map(|test| match test {
            Test::Above(_, than) | Test::Below(_, than) => {
                format!("{}{}", edit::kind(test), matches!(than, Much::Fixed(_)))
            }
            Test::Any(all) | Test::All(all) | Test::None(all) => {
                format!("{}[{}]", edit::kind(test), tests(all))
            }
            _ => edit::kind(test).to_string(),
        });
        parts.collect::<Vec<_>>().join(" ")
    }
    format!("{} {} {}", way.back, way.from.len(), tests(&way.when))
}

fn shape(work: Work) -> Shape {
    let path = work.open.path();
    let chosen: Vec<u64> = work.chosen.with(|c| c.iter().copied().collect());
    let what = match (&chosen[..], work.arrow.get()) {
        _ if path.is_none() => What::None,
        ([wires::EVERY], _) => What::Every,
        ([card], _) => wires::state(*card).map_or(What::Every, What::State),
        ([], Some(arrow)) => What::Arrow(arrow),
        ([], None) => What::Behaviour,
        (all, _) => What::Several(all.len()),
    };
    let ways = |it: &Behaviour, from: Option<usize>, to: Option<usize>| {
        let ways = edit::ways_of(it, from, to).into_iter();
        let ways = ways.map(|w| format!("way {w} {}", way_shape(&it.ways[w])));
        ways.collect::<Vec<_>>()
    };
    let mut parts = work.with(|it| match what {
        What::None | What::Several(_) => Vec::new(),
        What::Behaviour => {
            let own = |v: &Own| {
                let limits = (v.low.is_some(), v.high.is_some());
                format!("{:?} {:?} {limits:?}", v.holds, v.whose)
            };
            it.values.iter().map(own).collect()
        }
        What::Every => ways(it, None, None),
        What::Arrow(arrow) => ways(it, arrow.from, Some(arrow.to)),
        What::State(state) => {
            let Some(own) = it.states.get(state) else {
                return Vec::new();
            };
            let mut parts = ways(it, Some(state), None);
            parts.extend(own.does.iter().map(|task| {
                let names = task.set.iter().map(|(key, set)| (key, is_name(Some(set))));
                format!("do {} {:?}", task.what, names.collect::<Vec<_>>())
            }));
            parts.extend(own.score.iter().map(|s| {
                let is_fixed = matches!(s.of, Much::Fixed(_));
                format!("score {is_fixed}")
            }));
            parts.push(format!("in {}", wires::inside(it, Some(state)).len()));
            parts
        }
    });
    // Lists of names are made once, so they are made again for other names.
    if what != What::Behaviour {
        parts.extend(work.all_names());
    }
    if let What::State(own) = what {
        let others = |it: &Behaviour| {
            let others = it.states.iter().enumerate().filter(|(i, _)| *i != own);
            others.map(|(_, s)| s.name.clone()).collect::<Vec<_>>()
        };
        parts.extend(work.with(others));
        parts.extend(work.desk.files(ENDING));
    }
    Shape { path, what, parts }
}

/// The settings beside the graph.
pub fn side(work: Work) -> Element {
    let made = Dynamic::new(
        move || shape(work),
        move |shape| {
            let mut rows = Vec::new();
            untrack(|| match shape.what {
                What::None => {}
                What::Behaviour => behaviour(work, &mut rows),
                What::State(state) => state_rows(work, state, &mut rows),
                What::Several(count) => {
                    let remove = kit::button(icons::TRASH, "Remove the states", move |_| {
                        canvas::remove(work);
                    });
                    rows.push(title(format!("{count} states"), [remove]));
                }
                What::Every => {
                    rows.push(title("Every state", []));
                    ways(work, None, None, &mut rows);
                }
                What::Arrow(arrow) => {
                    rows.push(arrow_head(work, arrow));
                    ways(work, arrow.from, Some(arrow.to), &mut rows);
                }
            });
            Flex::column().with(rows)
        },
    );
    ScrollArea::new().with(made)
}

/// Something small that is said in a row of its own.
fn said(text: &'static str) -> Element {
    head(move || (text.into(), kit::LABEL), [])
}

/// One of several things that are known by their place in a list.
fn pick<T: Copy + PartialEq + 'static>(
    work: Work,
    name: &'static str,
    names: &[&str],
    all: &'static [T],
    read: impl Fn(&Behaviour) -> Option<T> + 'static,
    write: impl Fn(&mut Behaviour, T) + 'static,
) -> Option<Element> {
    let index = work.open.bind(
        "",
        move |doc: &Doc| all.iter().position(|v| Some(*v) == read(&doc.0)),
        move |doc, i: usize| {
            if let Some(new) = all.get(i) {
                write(&mut doc.0, *new);
            }
        },
    )?;
    Some(kit::choice(name, names, index))
}

fn behaviour(work: Work, rows: &mut Rows) {
    rows.push(title("Behaviour", []));
    rows.extend(named(
        "Begins with",
        pick(
            work,
            "Which state comes first",
            BEGINS,
            &BEGIN,
            |it| Some(it.begins),
            |it, new| it.begins = new,
        ),
    ));
    let add = kit::button(icons::PLUS, "Add a value", move |_| work.add_value());
    rows.push(title("Values", [add]));
    let values = work.with(|it| it.values.clone());
    if values.is_empty() {
        rows.push(said("What it remembers, such as its life"));
    }
    for (i, value) in values.iter().enumerate() {
        value_rows(work, i, value, rows);
    }
}

fn value_rows(work: Work, i: usize, value: &Own, rows: &mut Rows) {
    let open = work.open;
    let nth = i + 1;
    let get = move |doc: &Doc| doc.0.values.get(i).cloned();
    let name = open.line(
        format!("Name of value {nth}"),
        move |doc| Some(get(doc)?.name),
        move |doc, name| {
            _ = edit::rename_value(&mut doc.0, &work.can.get_untracked(), i, &name);
        },
    );
    let holds = pick(
        work,
        "What it is",
        HOLDS,
        &[Holds::Number, Holds::Target],
        move |it| Some(it.values.get(i)?.holds),
        move |it, new| it.values[i].holds = new,
    );
    let remove = kit::button(icons::CROSS, "Remove the value", move |_| {
        let doc = untrack(|| open.get());
        let Some(value) = doc.0.values.get(i) else {
            return;
        };
        if edit::is_used(&doc.0, &work.can.get_untracked(), &value.name) {
            work.desk.tell(format!("{} is still used", value.name));
        } else {
            work.edit("", |it| _ = it.values.remove(i));
        }
    });
    let mut fields = Vec::new();
    fields.extend(name.map(|f| (1.2, f)));
    fields.extend(holds.map(|f| (1.0, f)));
    fields.push((BUTTON, remove));
    rows.push(row("", fields));
    if value.holds == Holds::Number {
        let first = open.number(
            format!("Value {nth} in the beginning"),
            FAR,
            "",
            move |doc| Some(get(doc)?.first),
            move |doc, new| doc.0.values[i].first = new,
        );
        let drifts = open.number(
            format!("How much value {nth} goes up in a second"),
            FAR,
            "/s",
            move |doc| Some(get(doc)?.drifts),
            move |doc, new| doc.0.values[i].drifts = new,
        );
        let both = [first, drifts].into_iter().flatten();
        rows.push(row("  First, drifts", both.map(|f| (1.0, f)).collect()));
        let limit = |name: &'static str, is_high: bool| {
            let on = open.switch(
                format!("Value {nth} has a {name} limit"),
                move |doc| {
                    let own = get(doc)?;
                    Some(if is_high { own.high } else { own.low }.is_some())
                },
                move |doc, on| {
                    let own = &mut doc.0.values[i];
                    let new = on.then_some(if is_high { 1.0 } else { 0.0 });
                    *(if is_high { &mut own.high } else { &mut own.low }) = new;
                },
            );
            let number = open.number(
                format!("The {name} limit of value {nth}"),
                FAR,
                "",
                move |doc| {
                    let own = get(doc)?;
                    if is_high { own.high } else { own.low }
                },
                move |doc, new| {
                    let own = &mut doc.0.values[i];
                    *(if is_high { &mut own.high } else { &mut own.low }) = Some(new);
                },
            );
            [on.map(|f| (-44.0, f)), number.map(|f| (1.0, f))]
        };
        let limits = [limit("lowest", false), limit("highest", true)];
        let limits = limits.into_iter().flatten().flatten();
        rows.push(row("  Low, high", limits.collect()));
    }
    let whose = pick(
        work,
        "Who has the value",
        WHOSE,
        &WHO,
        move |it| Some(it.values.get(i)?.whose),
        move |it, new| it.values[i].whose = new,
    );
    rows.extend(named("  Whose", whose));
}

fn state_rows(work: Work, state: usize, rows: &mut Rows) {
    let open = work.open;
    let get = move |doc: &Doc| doc.0.states.get(state).cloned();
    let Some(own) = work.open.with(get) else {
        return;
    };
    let says = move || {
        let name = open.with(|doc| get(doc).map(|s| s.name));
        (name.unwrap_or_default(), kit::TITLE)
    };
    let copy = kit::button(icons::DUPLICATE, "Duplicate the state", move |_| {
        canvas::duplicate(work);
    });
    let remove = kit::button(icons::TRASH, "Remove the state", move |_| {
        canvas::remove(work);
    });
    rows.push(head(says, [copy, remove]));
    rows.extend(named(
        "Name",
        open.line(
            "Name of the state",
            move |doc| Some(get(doc)?.name),
            move |doc, name| _ = edit::rename_state(&mut doc.0, state, &name),
        ),
    ));
    let others = work.with(|it| {
        let own = edit::with_inner(it, &[state].into());
        let others = (0..it.states.len()).filter(|s| !own.contains(s));
        let names = others.map(|s| it.states[s].name.clone());
        [String::new()].into_iter().chain(names).collect()
    });
    let inside = open.one_of(
        "The state that it is a part of",
        others,
        "Nothing",
        move |doc| Some(get(doc)?.inside),
        move |doc, name| {
            let outer = wires::find(&doc.0, &name);
            _ = edit::move_into(&mut doc.0, state, outer);
        },
    );
    rows.extend(named("Is inside of", inside));
    let has_inner = work.with(|it| !wires::inside(it, Some(state)).is_empty());
    if has_inner || !own.file.is_empty() {
        let begins = pick(
            work,
            "Which state inside of it comes first",
            BEGINS,
            &BEGIN,
            move |it| Some(it.states.get(state)?.begins),
            move |it, new| it.states[state].begins = new,
        );
        rows.extend(named("Begins with", begins));
    }
    task_list(work, state, &own, rows);
    rows.push(title("Goes to", []));
    ways(work, Some(state), None, rows);
    scores(work, state, &own, rows);
    let now = work.open.path();
    let files = work.desk.files(ENDING).into_iter();
    let files = files.filter(|f| Some(f) != now.as_ref());
    let files = [String::new()].into_iter().chain(files).collect();
    let file = open.one_of(
        "A file whose states are inside of it",
        files,
        "None",
        move |doc| Some(get(doc)?.file),
        move |doc, file| doc.0.states[state].file = file,
    );
    rows.push(title("States of another file", []));
    rows.extend(named("File", file));
}

fn task_list(work: Work, state: usize, own: &State, rows: &mut Rows) {
    let add = kit::button(icons::PLUS, "Add a task", move |cx| {
        let entries = canvas::tasks(work, |name, about| {
            let what = name.to_owned();
            let add = move |_: &mut EventCx<'_>| {
                let new = canvas::task(work, &what);
                work.edit("", |it| {
                    if let Some(state) = it.states.get_mut(state) {
                        state.does.push(new);
                    }
                });
            };
            MenuEntry::item(name, None, add).detail(about)
        });
        Dropdown::new(entries)
            .width(380.0)
            .searchable("Search tasks", "There is no such task")
            .open(cx);
    });
    rows.push(title("Does", [add]));
    if own.does.is_empty() {
        rows.push(said("Nothing by itself"));
    }
    for (i, task) in own.does.iter().enumerate() {
        task_rows(work, [state, i], task, own.does.len(), rows);
    }
    if !own.does.is_empty() {
        let again = work.open.switch(
            "It begins again when all is done",
            move |doc| Some(doc.0.states.get(state)?.again),
            move |doc, on| doc.0.states[state].again = on,
        );
        rows.push(row(
            "Again",
            again.map(|f| (-44.0, f)).into_iter().collect(),
        ));
    }
}

fn task_at(it: &Behaviour, [state, i]: [usize; 2]) -> Option<&Task> {
    it.states.get(state)?.does.get(i)
}

fn task_rows(work: Work, at: [usize; 2], task: &Task, count: usize, rows: &mut Rows) {
    let [state, i] = at;
    let mut buttons = Vec::new();
    if i > 0 {
        buttons.push(kit::button(icons::UP, "Do it earlier", move |_| {
            work.edit("", |it| it.states[state].does.swap(i - 1, i));
        }));
    }
    buttons.push(kit::button(icons::CROSS, "Remove the task", move |_| {
        work.edit("", |it| _ = it.states[state].does.remove(i));
    }));
    rows.push(title(format!("{}. {}", i + 1, task.what), buttons));
    let can = work.can.get_untracked();
    let Some(kind) = can.task(&task.what) else {
        rows.push(said("The project has no such task"));
        return;
    };
    for setting in kind.settings {
        // What is not used with what is chosen would only be in the way.
        rows.push(setting_row(work, at, setting, task.set.get(setting.key)));
    }
    if i + 1 < count {
        let with = work.open.switch(
            format!("Task {} goes on together with the next one", i + 1),
            move |doc| Some(task_at(&doc.0, at)?.with_next),
            move |doc, on| doc.0.states[state].does[i].with_next = on,
        );
        let with = with.map(|f| (-44.0, f));
        rows.push(row("With the next", with.into_iter().collect()));
    }
}

/// Writes a setting of a task, or takes it away if it is as usual.
fn put(it: &mut Behaviour, [state, i]: [usize; 2], key: &str, set: Set, is_usual: bool) {
    let all = &mut it.states[state].does[i].set;
    if is_usual {
        all.remove(key);
    } else {
        all.insert(key.into(), set);
    }
}

fn setting_row(work: Work, at: [usize; 2], setting: &Setting, now: Option<&Set>) -> Element {
    let open = work.open;
    let Setting {
        key, name, takes, ..
    } = *setting;
    let long = format!("{name} of task {}", at[1] + 1);
    let get = move |doc: &Doc| Some(task_at(&doc.0, at)?.set.get(key).cloned());
    let text = move |doc: &Doc, usual: &str| {
        Some(match get(doc)? {
            Some(Set::Text(text)) => text,
            _ => usual.to_owned(),
        })
    };
    let one_of = |all: Vec<String>, none: &str, usual: &'static str| {
        let all = if all.iter().any(|n| n == usual) || usual.is_empty() {
            all
        } else {
            [usual.to_owned()].into_iter().chain(all).collect()
        };
        open.one_of(
            name,
            all,
            none,
            move |doc| text(doc, usual),
            move |doc, new| {
                let is_usual = new == usual;
                put(&mut doc.0, at, key, Set::Text(new), is_usual);
            },
        )
    };
    let field = match takes {
        Takes::Switch(usual) => {
            let field = open.switch(
                long,
                move |doc| match get(doc)? {
                    Some(Set::Switch(on)) => Some(on),
                    _ => Some(usual),
                },
                move |doc, on| put(&mut doc.0, at, key, Set::Switch(on), on == usual),
            );
            return row(name, field.map(|f| (-44.0, f)).into_iter().collect());
        }
        Takes::Number { usual, range, unit } => {
            let is_value = is_name(now);
            let field = if is_value {
                one_of(work.names(false), "None", "")
            } else {
                open.number(
                    long,
                    [range.0, range.1].map(f64::from),
                    unit,
                    move |doc| match get(doc)? {
                        Some(Set::Number(number)) => Some(number),
                        Some(_) => None,
                        None => Some(usual),
                    },
                    move |doc, new| {
                        #[expect(clippy::float_cmp, reason = "it was not calculated")]
                        put(&mut doc.0, at, key, Set::Number(new), new == usual);
                    },
                )
            };
            let mut fields: Vec<_> = field.map(|f| (1.0, f)).into_iter().collect();
            fields.push((
                BUTTON,
                value_button(work, is_value, move |it, value| {
                    let new = value.map(Set::Text);
                    let is_usual = new.is_none();
                    put(it, at, key, new.unwrap_or(Set::Number(usual)), is_usual);
                }),
            ));
            return row(name, fields);
        }
        Takes::Vector(usual) => {
            let fields = (0..3).filter_map(|axis| {
                open.number(
                    format!("{} of {long}", ["X", "Y", "Z"][axis]),
                    FAR,
                    "",
                    move |doc| match get(doc)? {
                        Some(Set::Vector(all)) => Some(all[axis]),
                        _ => Some(usual[axis]),
                    },
                    move |doc, new| {
                        let mut all = match get(doc).flatten() {
                            Some(Set::Vector(all)) => all,
                            _ => usual,
                        };
                        all[axis] = new;
                        put(&mut doc.0, at, key, Set::Vector(all), all == usual);
                    },
                )
            });
            return row(name, fields.map(|f| (1.0, f)).collect());
        }
        Takes::Text(usual) => open.line(
            long,
            move |doc| text(doc, usual),
            move |doc, new| {
                let is_usual = new == usual;
                put(&mut doc.0, at, key, Set::Text(new), is_usual);
            },
        ),
        Takes::Choice(names) => {
            let all = names.iter().map(|n| (*n).to_owned()).collect();
            one_of(all, "None", names.first().copied().unwrap_or_default())
        }
        Takes::File(endings) => {
            let files = work.desk.files(endings).into_iter();
            let files = [String::new()].into_iter().chain(files).collect();
            one_of(files, "None", "")
        }
        Takes::Target(usual) => one_of(work.names(true), "None", usual),
        Takes::Value => {
            let own = work.with(|it| it.values.iter().map(|v| v.name.clone()).collect());
            one_of(own, "Choose a value", "")
        }
    };
    row(name, field.map(|f| (1.0, f)).into_iter().collect())
}

/// Lets a number come from a value, or be a number again.
fn value_button(
    work: Work,
    is_value: bool,
    write: impl Fn(&mut Behaviour, Option<String>) + 'static,
) -> Element {
    let (icon, name) = if is_value {
        (icons::RESET, "Use a number")
    } else {
        (icons::CHAIN, "Use a value")
    };
    kit::button(icon, name, move |_| {
        let first = untrack(|| work.names(false)).into_iter().next();
        work.edit("", |it| write(it, first.filter(|_| !is_value)));
    })
}

/// A number or a value, with a button to change between them.
fn much(
    work: Work,
    long: &'static str,
    now: &Much,
    read: impl Fn(&Behaviour) -> Option<Much> + Copy + 'static,
    write: impl Fn(&mut Behaviour, Much) + Copy + 'static,
) -> Vec<(f32, Element)> {
    let is_value = matches!(now, Much::Value(_));
    let field = if is_value {
        work.open.one_of(
            long,
            work.names(false),
            "None",
            move |doc| match read(&doc.0)? {
                Much::Value(name) => Some(name),
                Much::Fixed(_) => None,
            },
            move |doc, name| write(&mut doc.0, Much::Value(name)),
        )
    } else {
        work.open.number(
            long,
            FAR,
            "",
            move |doc| match read(&doc.0)? {
                Much::Fixed(number) => Some(number),
                Much::Value(_) => None,
            },
            move |doc, number| write(&mut doc.0, Much::Fixed(number)),
        )
    };
    let button = value_button(work, is_value, move |it, value| {
        write(it, value.map_or(Much::Fixed(1.0), Much::Value));
    });
    let field = field.map(|f| (1.0, f));
    field.into_iter().chain([(BUTTON, button)]).collect()
}

fn scores(work: Work, state: usize, own: &State, rows: &mut Rows) {
    let outer = |it: &Behaviour| match wires::around(it, state).first() {
        Some(outer) => it.states[*outer].begins,
        None => it.begins,
    };
    // They count only where the best one is chosen.
    if own.score.is_empty() && work.with(outer) != Begins::Best {
        return;
    }
    let add = kit::button(icons::PLUS, "Add a score", move |_| {
        work.edit("", |it| it.states[state].score.push(Score::default()));
    });
    rows.push(title("Matters", [add]));
    if own.score.is_empty() {
        rows.push(said("Always by half"));
    }
    for (i, score) in own.score.iter().enumerate() {
        let get = move |it: &Behaviour| it.states.get(state)?.score.get(i).cloned();
        let mut fields = much(
            work,
            "What the score looks at",
            &score.of,
            move |it| Some(get(it)?.of),
            move |it, new| it.states[state].score[i].of = new,
        );
        let remove = kit::button(icons::CROSS, "Remove the score", move |_| {
            work.edit("", |it| _ = it.states[state].score.remove(i));
        });
        fields.push((BUTTON, remove));
        rows.push(row("By", fields));
        let from = work.open.number(
            format!("Score {} is 0 here", i + 1),
            FAR,
            "",
            move |doc| Some(get(&doc.0)?.from),
            move |doc, new| doc.0.states[state].score[i].from = new,
        );
        let to = work.open.number(
            format!("Score {} is 1 here", i + 1),
            FAR,
            "",
            move |doc| Some(get(&doc.0)?.to),
            move |doc, new| doc.0.states[state].score[i].to = new,
        );
        let both = [from, to].into_iter().flatten();
        rows.push(row("  From, to", both.map(|f| (1.0, f)).collect()));
    }
}

/// The name of an arrow, with a button for another way.
fn arrow_head(work: Work, arrow: Arrow) -> Element {
    let says = move || {
        let text = work.with(|it| {
            let name = |state: usize| Some(it.states.get(state)?.name.clone());
            let from = match arrow.from {
                Some(from) => name(from)?,
                None => "Every state".into(),
            };
            Some(format!("{from} to {}", name(arrow.to)?))
        });
        (text.unwrap_or_default(), kit::TITLE)
    };
    let add = kit::button(icons::PLUS, "Add another way", move |_| {
        work.edit("", |it| edit::connect(it, arrow));
    });
    head(says, [add])
}

fn ways(work: Work, from: Option<usize>, to: Option<usize>, rows: &mut Rows) {
    let doc = work.open.get();
    let it = &doc.0;
    let ways = edit::ways_of(it, from, to);
    if ways.is_empty() {
        rows.push(said("Drag from the dot at its edge to another state"));
    }
    for (nth, &w) in ways.iter().enumerate() {
        let way = &it.ways[w];
        let mut buttons = Vec::new();
        if let Some(&before) = nth.checked_sub(1).and_then(|n| ways.get(n)) {
            // The first one that can be gone is taken.
            let up = move |_: &mut EventCx<'_>| {
                work.edit("", |it| {
                    let above = it.ways.remove(before);
                    it.ways.insert(w, above);
                });
            };
            let name = "Ask this way before the one above";
            buttons.push(kit::button(icons::UP, name, up));
        }
        buttons.push(kit::button(icons::PLUS, "Add a condition", move |_| {
            work.edit("", |it| {
                it.ways[w]
                    .when
                    .push(Test::Above("seconds".into(), Much::Fixed(1.0)));
            });
        }));
        buttons.push(kit::button(icons::TRASH, "Remove the way", move |_| {
            work.edit("", |it| edit::cut(it, w, from));
        }));
        let says = move || {
            let text = work.with(|it| {
                let way = it.ways.get(w)?;
                Some(match way.back {
                    true if way.to.is_empty() => "Back to where it was".into(),
                    true => format!("Back, or to {}", way.to),
                    false => format!("To {}", way.to),
                })
            });
            (text.unwrap_or_default(), kit::TITLE)
        };
        rows.push(head(says, buttons));
        if way.when.is_empty() {
            let text = if way.from.is_empty() {
                "As soon as a state is over"
            } else {
                "When all is done"
            };
            rows.push(said(text));
        }
        for (i, test) in way.when.iter().enumerate() {
            test_rows(work, w, &[i], test, rows);
        }
        if way.from.len() > 1 {
            rows.push(said("Begins in several states"));
        }
        let back = work.open.switch(
            format!("Way {} leads back to where it was before", w + 1),
            move |doc| Some(doc.0.ways.get(w)?.back),
            move |doc, on| doc.0.ways[w].back = on,
        );
        rows.push(row("Back", back.map(|f| (-44.0, f)).into_iter().collect()));
    }
}

/// A condition, and those inside of it below.
fn test_rows(work: Work, w: usize, path: &[usize], test: &Test, rows: &mut Rows) {
    let open = work.open;
    let own: Vec<usize> = path.to_vec();
    let at = own.clone();
    let get = move |doc: &Doc| edit::test_at(doc.0.ways.get(w)?, &at).cloned();
    let at = own.clone();
    let put = move |it: &mut Behaviour, new: Test| {
        let test = it.ways.get_mut(w).and_then(|way| edit::test_mut(way, &at));
        if let Some(test) = test {
            *test = new;
        }
    };
    let (seen, change) = (get.clone(), put.clone());
    let kind = open.bind("", move |doc| Some(edit::kind(&seen(doc)?)), {
        let get = get.clone();
        move |doc, kind: usize| {
            if let Some(test) = get(doc) {
                change(&mut doc.0, edit::turn_into(&test, kind));
            }
        }
    });
    let kind = kind.map(|k| kit::choice("What is asked", edit::TESTS, k));
    let at = own.clone();
    let remove = kit::button(icons::CROSS, "Remove the condition", move |_| {
        work.edit("", |it| {
            let list = it.ways.get_mut(w).and_then(|way| edit::list_of(way, &at));
            if let (Some(list), Some(last)) = (list, at.last()) {
                list.remove(*last);
            }
        });
    });
    let ahead = "  ".repeat(path.len() - 1);
    let joint = if path.last() == Some(&0) { "If" } else { "and" };
    // Between those inside of others, their kind says how they belong together.
    let label = if path.len() == 1 { joint } else { "\u{00b7}" };
    let label = format!("{ahead}{label}");
    if let Test::Any(all) | Test::All(all) | Test::None(all) = test {
        let at = own.clone();
        let add = kit::button(icons::PLUS, "Add a condition inside", move |_| {
            work.edit("", |it| {
                let test = it.ways.get_mut(w).and_then(|way| edit::test_mut(way, &at));
                if let Some(all) = test.and_then(edit::inner) {
                    all.push(Test::Above("seconds".into(), Much::Fixed(1.0)));
                }
            });
        });
        let mut fields: Vec<_> = kind.map(|k| (1.0, k)).into_iter().collect();
        fields.extend([(BUTTON, add), (BUTTON, remove)]);
        rows.push(row(label, fields));
        for (i, test) in all.iter().enumerate() {
            let inner: Vec<usize> = path.iter().copied().chain([i]).collect();
            test_rows(work, w, &inner, test, rows);
        }
        return;
    }
    let (seen, asks, change) = (get.clone(), get.clone(), put.clone());
    let read_name = move |doc: &Doc| match seen(doc)? {
        Test::Above(name, _) | Test::Below(name, _) => Some(name),
        Test::On(name) | Test::Off(name) | Test::Fired(name) => Some(name),
        _ => None,
    };
    let write_name = move |doc: &mut Doc, new: String| {
        let test = match asks(doc) {
            Some(Test::Above(_, than)) => Test::Above(new, than),
            Some(Test::Below(_, than)) => Test::Below(new, than),
            Some(Test::On(_)) => Test::On(new),
            Some(Test::Off(_)) => Test::Off(new),
            Some(Test::Fired(_)) => Test::Fired(new),
            _ => return,
        };
        change(&mut doc.0, test);
    };
    let name = match test {
        Test::Fired(_) => open.line("The name of what happens", read_name, write_name),
        Test::On(_) | Test::Off(_) => {
            let names = work.all_names();
            open.one_of(
                "The value that is asked",
                names,
                "None",
                read_name,
                write_name,
            )
        }
        _ => {
            let names = work.names(false);
            open.one_of(
                "The value that is asked",
                names,
                "None",
                read_name,
                write_name,
            )
        }
    };
    let mut fields: Vec<_> = name.map(|f| (1.1, f)).into_iter().collect();
    fields.extend(kind.map(|k| (1.0, k)));
    fields.push((BUTTON, remove));
    rows.push(row(label, fields));
    if let Test::Above(_, than) | Test::Below(_, than) = test {
        rows.push(row(
            format!("{ahead}  than"),
            than_fields(work, w, own, than),
        ));
    }
}

/// What a value is compared with.
fn than_fields(work: Work, w: usize, at: Vec<usize>, now: &Much) -> Vec<(f32, Element)> {
    // The path is as long as conditions are deep, so it is kept where it lives long enough.
    let at = ae_editor::astra::reactive::signal(at);
    much(
        work,
        "The other side",
        now,
        move |it| match edit::test_at(it.ways.get(w)?, &at.get_untracked())? {
            Test::Above(_, than) | Test::Below(_, than) => Some(than.clone()),
            _ => None,
        },
        move |it, new| {
            let way = it.ways.get_mut(w);
            let test = way.and_then(|way| edit::test_mut(way, &at.get_untracked()));
            if let Some(Test::Above(_, than) | Test::Below(_, than)) = test {
                *than = new;
            }
        },
    )
}
